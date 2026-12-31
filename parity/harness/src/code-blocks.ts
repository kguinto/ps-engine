// Finds which blocks of a function's code have run, using Node's own coverage.
//
// Node's inspector counts how often each block of each loaded script runs, without
// changing the script. Counting has to start before Showdown is loaded, or functions that
// were compiled earlier are only counted whole. It counts since it was last asked, so
// asking after every battle tells the battles apart. The inspector answers a session in its own
// thread before `post` returns, so it can also be asked in the middle of a battle, as
// filler-stretches.ts does at each move.
//
// What it can't see: an `if` with no `else` whose condition was always true, and
// different values taking the same path.
//
// Code that V8 has optimized, with Maglev or TurboFan, doesn't count its own calls, nor those
// of what it inlines. So a function that's called often enough to be optimized can show as not
// run in a battle that ran it, and which functions get there depends on how many battles ran
// before in the same thread. Counting turns both compilers off, for the whole process, before
// it starts. That makes measuring slower, but each battle's count exact.
//
// A block is named by its code, not its place in the file, so that a change elsewhere in
// Showdown doesn't rename it. The code is shown with its whitespace collapsed, and cut short
// after 120 characters. If what's shown is also in the function's source before the block,
// the name has a number: `return false; (3)` has `return false;` twice before it. Every
// place counts, whether it ran or not, even inside a longer block or a comment, as long as
// it ends before the block starts. So a name depends only on Showdown's source and where
// the block starts and ends: running another block can't change it. That matters because
// `parity/coverage-excluded.toml` names blocks this way. Numbering only the blocks that were
// missed, as was done at first, renamed a block whenever an earlier one with the same code
// started to run.
//
// Blocks that only run in an older generation are left out, because Champions always runs
// as the newest. What's recognized is what comes straight after a check such as
// `this.gen <= 5`: the body of an `if`, the rest of a condition, or a ternary's first
// half. An `else` isn't, nor a ternary's second half, nor code that something before the check
// can lead to by itself, so its block shows as never having run.

import { readFileSync } from 'node:fs';
import { Session } from 'node:inspector';
import { setFlagsFromString } from 'node:v8';
import type { Profiler, Runtime } from 'node:inspector';
import { fileURLToPath } from 'node:url';

/** Where a function is in a script, as character positions. */
export interface Place {
  /** The script's path. */
  file: string;
  start: number;
  end: number;
}

/** Where the inspector says a function is. Node's types leave this out. */
interface Location {
  scriptId: string;
  lineNumber: number;
  columnNumber?: number;
}

/** For each script, a 1 for each character of code that has run. */
export type Ran = Map<string, Uint8Array>;

/** Longer code is cut short: it only has to be recognized. */
const MAX_LENGTH = 120;

const pathOf = (url: string) => (url.startsWith('file:') ? fileURLToPath(url) : url);

/** Counts which code runs. Make one before loading the code to count. */
export class BlockCounter {
  readonly #session = new Session();

  /** The scripts to count, once {@link BlockCounter.locate} has found them. */
  readonly #texts = new Map<string, string>();

  private constructor() {
    this.#session.connect();
  }

  /** Asks the inspector something, and gives its answer at once. */
  #post(method: string, params: object = {}): unknown {
    let answer: { error: Error | null; result: object | undefined } | null = null;
    this.#session.post(method, params, (error: Error | null, result?: object) => {
      answer = { error, result };
    });

    if (answer === null) {
      throw new Error(`the inspector didn't answer ${method} at once`);
    }

    const { error, result } = answer as { error: Error | null; result: object | undefined };

    if (error) {
      throw error;
    }

    return result;
  }

  static start(): BlockCounter {
    // Every thread shares the flags, and code compiled before this is counted anyway.
    setFlagsFromString('--no-opt');
    setFlagsFromString('--no-maglev');
    const counter = new BlockCounter();
    counter.#post('Profiler.enable');
    counter.#post('Profiler.startPreciseCoverage', { callCount: true, detailed: true });
    return counter;
  }

  #take(): Profiler.ScriptCoverage[] {
    const taken = this.#post('Profiler.takePreciseCoverage');
    return (taken as Profiler.TakePreciseCoverageReturnType).result;
  }

  /** Where each function is. Only the scripts they're in are counted afterwards. */
  locate(functions: object[]): Place[] {
    const scripts = new Map(this.#take().map(script => [script.scriptId, script]));
    const lines = new Map<string, number[]>();

    return this.#locationsOf(functions).map(({ scriptId, lineNumber, columnNumber }) => {
      const script = scripts.get(scriptId);

      if (!script) {
        throw new Error('a function is in a script that was loaded before counting started');
      }

      const file = pathOf(script.url);
      const text = this.#texts.get(file) ?? readFileSync(file, 'utf8');
      this.#texts.set(file, text);
      const starts = lines.get(file) ?? [0, ...[...text.matchAll(/\n/g)].map(m => m.index + 1)];
      lines.set(file, starts);
      const at = (starts[lineNumber] as number) + (columnNumber ?? 0);
      // The position is inside the function, after its name. Functions come outermost first.
      const range = script.functions
        .map(f => f.ranges[0] as Profiler.CoverageRange)
        .findLast(r => r.startOffset <= at && at < r.endOffset);

      if (!range || range.startOffset === 0) {
        throw new Error(`${file}:${lineNumber + 1}: can't find the function here`);
      }

      return { file, start: range.startOffset, end: range.endOffset };
    });
  }

  #locationsOf(functions: object[]): Location[] {
    // The inspector can only be handed values through a global.
    const holder = globalThis as { inspected?: object[] };
    holder.inspected = functions;
    const locations = functions.map((_, i) => {
      const expression = `inspected[${i}]`;
      const { result } = this.#post('Runtime.evaluate', {
        expression,
      }) as Runtime.EvaluateReturnType;
      const { internalProperties = [] } = this.#post('Runtime.getProperties', {
        objectId: result.objectId as string,
        ownProperties: true,
      }) as Runtime.GetPropertiesReturnType;
      const location = internalProperties.find(p => p.name === '[[FunctionLocation]]');
      return location?.value?.value as Location;
    });
    delete holder.inspected;
    return locations;
  }

  /** What has run since this was last asked, in the scripts of the functions located. */
  ran(): Ran {
    const ran: Ran = new Map();

    for (const script of this.#take()) {
      const file = pathOf(script.url);
      const text = this.#texts.get(file);

      if (text !== undefined) {
        const marks = new Uint8Array(text.length);

        // Outer ranges come before the ones inside them, which correct them.
        for (const { startOffset, endOffset, count } of script.functions.flatMap(f => f.ranges)) {
          // The whole script "runs" when it's loaded, which says nothing about a battle.
          if (startOffset > 0) {
            marks.fill(count > 0 ? 1 : 0, startOffset, endOffset);
          }
        }

        ran.set(file, marks);
      }
    }

    return ran;
  }

  stop() {
    this.#session.disconnect();
  }
}

/** Whether any of a function ran. */
export function hasRun(ran: Ran, { file, start, end }: Place): boolean {
  return ran.get(file)?.subarray(start, end).includes(1) ?? false;
}

/** Adds what ran in `more` to `total`. */
export function addRan(total: Ran, more: Ran) {
  for (const [file, marks] of more) {
    const sum = total.get(file);

    if (sum) {
      // Most code either ran in both or in neither, so go from one marked stretch to the next.
      for (let from = marks.indexOf(1); from >= 0;) {
        const end = marks.indexOf(0, from);
        const to = end < 0 ? marks.length : end;
        sum.fill(1, from, to);
        from = marks.indexOf(1, to);
      }
    } else {
      total.set(file, marks.slice());
    }
  }
}

/** Whether a check of the generation is true for this one. */
function holds(generation: number, operator: string, limit: number): boolean {
  switch (operator) {
    case '<':
      return generation < limit;
    case '<=':
      return generation <= limit;
    case '>':
      return generation > limit;
    case '>=':
      return generation >= limit;
    case '===':
      return generation === limit;
    default:
      return generation !== limit;
  }
}

/** Whether a check of the generation, just before this code, means it never runs. */
function otherGeneration(before: string, code: string, generation: number): boolean {
  const check = String.raw`\bthis(?:\.battle)?\.gen (<=?|>=?|===|!==) (\d+)`;
  // The rest of a condition, or a ternary's first half, straight after the check.
  const joined = new RegExp(String.raw`${check}\s*$`).exec(before);
  const joiner = /^(&&|\|\||\?(?![.?]))/.exec(code)?.[1];

  if (joined && joiner) {
    const [, operator = '', limit] = joined;
    const line = before.slice(before.lastIndexOf('\n', joined.index) + 1, joined.index);
    // Something earlier can lead here whatever the check says: `x && check || code` when x is
    // false, and `x || check ? code` when it's true. `x || check && code` always needs it.
    const bypassed =
      (joiner === '||' && /&&\s*$/.test(line)) || (joiner === '?' && line.includes('||'));
    return !bypassed && holds(generation, operator, Number(limit)) === (joiner === '||');
  }

  // An `if` that starts with the check, and needs it to be true.
  const body = new RegExp(String.raw`\bif \(${check}(?: && [^\n|]*)?\) \{?\s*$`).exec(before);
  return body !== null && !holds(generation, body[1] ?? '', Number(body[2]));
}

/** A block that hasn't run. */
export interface Missed {
  /**
   * Its code, perhaps cut short, with a number if that's also in the function's source
   * before it: one more than the number of places it's there.
   */
  name: string;
  code: string;
  /** Where it starts in the script. */
  start: number;
  /** Where it ends in the script. */
  end: number;
}

/** How many places `code` is in `text`, counting overlapping ones. */
function placesOf(text: string, code: string): number {
  let count = 0;

  for (let at = text.indexOf(code); at >= 0; at = text.indexOf(code, at + 1)) {
    count += 1;
  }

  return count;
}

/**
 * Each block in a function that hasn't run, in order. A block is numbered when the code its
 * name shows is also in the function's source before it, whether that code ran or not.
 *
 * @param text - the whole script the function is in
 */
export function missedBlocks(
  text: string,
  ran: Uint8Array,
  { start, end }: Place,
  generation: number,
): Missed[] {
  const missed: Missed[] = [];
  let from = start;

  while (from < end) {
    let to = from;

    while (to < end && ran[to] === ran[from]) {
      to += 1;
    }

    const code = text.slice(from, to).replace(/\s+/g, ' ').trim();

    // What's left between two blocks can be only a bracket.
    if (
      !ran[from] &&
      /\w/.test(code) &&
      !otherGeneration(text.slice(start, from), code, generation)
    ) {
      const shown = code.slice(0, MAX_LENGTH);
      const short = code.length > MAX_LENGTH ? `${shown}…` : code;
      // Only the source before the block is searched, so a place that runs on into the block
      // doesn't count. An earlier block with the same name is a place, so names don't repeat.
      const number = placesOf(text.slice(start, from).replace(/\s+/g, ' '), shown) + 1;
      missed.push({
        name: number > 1 ? `${short} (${number})` : short,
        code,
        start: from,
        end: to,
      });
    }

    from = to;
  }

  return missed;
}
