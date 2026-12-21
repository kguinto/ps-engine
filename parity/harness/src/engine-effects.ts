// Finds which of the battle engine's code is about one effect, so that coverage can count it
// towards that effect. What Levitate does is in `Pokemon.isGrounded`, for example, and part
// of what Roost does is too.
//
// A block of code is about an effect if it only runs once a check has found that effect: it
// comes straight after the check, as the body of an `if` or the rest of a condition. If
// something else could lead to it as well, such as the other half of an `||`, or if the
// check is that the effect isn't there, it stays the battle engine's.
//
// The check has to be in one of the ways Showdown writes them, and on the block's own line,
// where Showdown's build puts the whole of a condition. One that isn't recognised leaves the
// block with the battle engine, so nothing goes uncounted.

import { readFileSync } from 'node:fs';

import { hasRun, missedBlocks } from './code-blocks.ts';
import type { EffectReport } from './effect-report.ts';
import type { Measured } from './measure.ts';

/** The ways Showdown checks for an effect, with the kinds of effect each could mean. */
const CHECKS: [RegExp, string[]][] = [
  [/\bhasAbility\("([^"]+)"\)/g, ['ability']],
  [/\bhasItem\("([^"]+)"\)/g, ['item']],
  [/\.ability === "([^"]+)"/g, ['ability']],
  [/\.item === "([^"]+)"/g, ['item']],
  [/\.status === "([^"]+)"/g, ['condition']],
  [/\b(?:move|moveSlot)\.id === "([^"]+)"/g, ['move']],
  // A volatile condition is named after the move it belongs to, if there is one.
  [/\.volatiles\["([^"]+)"\]/g, ['move', 'condition']],
  [/"([^"]+)" in (?:this|pokemon|target)\.volatiles/g, ['move', 'condition']],
  [/\.pseudoWeather\["([^"]+)"\]/g, ['move']],
];

/** What binds less tightly than `&&`, or ends a statement. `?.` does neither. */
const LOOSER = /\|\||\?\?|\?(?!\.)|[:,;{}]/g;

/** The start of the last condition open at the end of `line`, and what's outside brackets in
 * it, with everything inside brackets blanked out. */
function openCondition(line: string): { text: string; outside: string } {
  let depth = 0;
  let start = 0;
  const outside = line.split('');

  // Backwards, to the bracket that isn't closed.
  for (let i = line.length - 1; i >= 0; i -= 1) {
    const c = line[i];

    if (c === ')') {
      depth += 1;
    } else if (c === '(') {
      depth -= 1;
    }

    if (depth < 0) {
      start = i + 1;
      break;
    }

    if (depth > 0 || c === '(') {
      outside[i] = ' ';
    }
  }

  return { text: line.slice(start), outside: outside.slice(start).join('') };
}

/**
 * The effect that a block of code is about, such as `move:roost`, or null.
 *
 * @param before - the method's code up to the block
 * @param code - the block
 * @param listed - whether an effect is one that's counted
 */
export function effectBehind(
  before: string,
  code: string,
  listed: (effect: string) => boolean,
): string | null {
  const line = before.slice(before.lastIndexOf('\n') + 1).trimEnd();
  let condition;

  if (code.startsWith('&&')) {
    condition = openCondition(line);
    // `a || b && code` needs b, whatever a is, and so does `a ? c : b && code`.
    const last = [...condition.outside.matchAll(LOOSER)].at(-1);
    const from = last ? last.index + last[0].length : 0;
    condition = { text: condition.text.slice(from), outside: condition.outside.slice(from) };
  } else if (/\bif \(.*\)$/.test(line)) {
    const [, inside = ''] = /\bif \((.*)\)$/.exec(line) ?? [];
    condition = openCondition(inside);
  }

  // In an `if`, the other side of an operator like that could be what led here.
  if (!condition || condition.outside.search(LOOSER) !== -1) {
    return null;
  }

  const found = new Set<string>();

  for (const part of split(condition)) {
    for (const [check, kinds] of CHECKS) {
      for (const { 1: name = '', index, 0: all } of part.matchAll(check)) {
        const id = name.toLowerCase().replace(/[^a-z0-9]/g, '');
        const effect = kinds.map(kind => `${kind}:${id}`).find(listed);
        const whole = index + all.length === part.length;
        // `return !x` and `y === x` don't say that the effect is there.
        const plain = !/!|==/.test(part.slice(0, index));

        if (effect && whole && plain) {
          found.add(effect);
        }
      }
    }
  }

  // With two, it's about how they work together, which is neither's own code.
  return found.size === 1 ? ([...found][0] as string) : null;
}

/** The parts of a condition that all have to be true. */
function split({ text, outside }: { text: string; outside: string }): string[] {
  const parts: string[] = [];
  let from = 0;

  for (const { index } of outside.matchAll(/&&/g)) {
    parts.push(text.slice(from, index).trim());
    from = index + 2;
  }

  return [...parts, text.slice(from).trim()].filter(part => part !== '');
}

/**
 * Moves each missed block that's about one effect from the battle engine's reports to that
 * effect's, under the method it's in, such as `engine:pokemon isGrounded`.
 *
 * @param reports - the battle engine's, without what's excluded, by class. Changed.
 * @param effects - every effect that's counted. Changed.
 */
export function creditEffects(
  reports: Record<string, EffectReport>,
  effects: Record<string, EffectReport>,
  {
    engine,
    generation,
    ranInScenarios: ran,
  }: Pick<Measured, 'engine' | 'generation' | 'ranInScenarios'>,
) {
  const texts = new Map([...ran.keys()].map(file => [file, readFileSync(file, 'utf8')]));
  const listed = (effect: string) => Object.hasOwn(effects, effect);

  for (const { effect: part, name, place } of engine) {
    const report = reports[part];
    const marks = ran.get(place.file);
    // A method can be called `constructor`, which every object has.
    const counted =
      report?.missed && Object.hasOwn(report.missed, name) ? report.missed[name] : undefined;

    if (report?.missed && counted && marks && hasRun(ran, place)) {
      const text = texts.get(place.file) as string;
      const left = new Set(counted);

      for (const block of missedBlocks(text, marks, place, generation)) {
        const effect = left.has(block.name)
          ? effectBehind(text.slice(place.start, block.start), block.code, listed)
          : null;
        const entry = effect === null ? undefined : effects[effect];

        if (entry) {
          left.delete(block.name);
          ((entry.missed ??= {})[`${part} ${name}`] ??= []).push(block.name);
        }
      }

      report.missed[name] = [...left];

      if (left.size === 0) {
        delete report.missed[name];
      }
    }
  }
}
