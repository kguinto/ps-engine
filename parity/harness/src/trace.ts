// Plays a recording again on Showdown and writes down more than the recording keeps,
// for the parity viewer: where in the log each number was drawn and each tie was
// named, Showdown's stack trace for each roll (from call-stack.ts), which effects did
// something (from effect-calls.ts), the order moves were put in, and each calculation
// step by step: damage, speed and accuracy (from damage.ts, speed.ts and accuracy.ts).
//
// It plays from the recording's numbers, not its seed, through `replay` in playback.ts,
// which checks that the battle comes out exactly as recorded, step by step, so the trace
// is certain to be of the same battle and a failure names the first step that differs.
// Like the recorder, it only wraps methods of one battle: nothing in Showdown is
// changed. Wrapping changes nothing Showdown does either; the check would catch it.
//
// A position is the number of the step's log lines written before the event, counting
// only the lines the recording keeps. So an event at 0 came before the step's first
// line. The trace's shapes are in scenario.ts, since the Rust side reads them too.

import { watchAccuracy } from './accuracy.ts';
import { showdownStack } from './call-stack.ts';
import { watchDamage } from './damage.ts';
import { watchEffects } from './effect-calls.ts';
import type { EffectCall } from './effect-calls.ts';
import { wrapMethod } from './method-wrap.ts';
import type { Names } from './names.ts';
import { replay } from './playback.ts';
import { battleLineFlags, possibleResults } from './recorder.ts';
import type {
  EffectTrace,
  Recording,
  Scenario,
  StackFrame,
  StepTrace,
  Trace,
  TraceEvent,
} from './scenario.ts';
import type { Battle, Pokemon, Showdown } from './showdown.ts';
import { watchSpeed } from './speed.ts';
import { in4096 } from './calculation.ts';
import type { Traced, Tracing } from './calculation.ts';

const isPokemon = (x: unknown): x is Pokemon =>
  typeof x === 'object' && x !== null && 'getSlot' in x;

function holderOf(holder: unknown): string | null {
  if (isPokemon(holder)) {
    return holder.getSlot();
  }

  if (
    typeof holder === 'object' &&
    holder !== null &&
    'sideConditions' in holder &&
    'id' in holder
  ) {
    return String(holder.id);
  }

  return null;
}

/** A value as JSON, or a note for one that can't be shown that way. */
function show(value: unknown): string {
  if (value === null || ['number', 'boolean', 'string'].includes(typeof value)) {
    return JSON.stringify(value);
  }

  return `(${typeof value})`;
}

/** Watches one battle and collects its events, step by step. */
class Tracer {
  #battle: Traced;

  #names: Names;

  /** Where Showdown's build is. */
  #dir: string;

  /** Stack traces taken for rolls, each once, by their JSON. */
  #stacks = new Map<string, number>();

  #events: (TraceEvent & { raw: number })[] = [];

  #quiet = 0;

  #seen = new Set<string>();

  #seenUnnamed = 0;

  #rolls = 0;

  #draws = 0;

  /** How deep in events Showdown is. */
  #depth = 0;

  /** Events whose handlers are being collected for a calculation, innermost last. */
  #open: { depth: number; effects: EffectTrace[] }[] = [];

  #lastOrder = '';

  /** Where in the raw log the step being traced started. */
  #start = 0;

  constructor(battle: Battle, names: Names, dir: string) {
    this.#battle = battle as Traced;
    this.#names = names;
    this.#dir = dir;
    this.#watchNumbers();
    // Before the calculations, whose wrappers of `runEvent` have to go around this one's.
    this.#watchEffects();
    const tracing = this.#tracing();
    watchDamage(tracing);
    watchSpeed(tracing);
    watchAccuracy(tracing);
    this.#watchOrder();
  }

  /** What a calculation's tracer is given. */
  #tracing(): Tracing {
    return {
      battle: this.#battle,
      depth: () => this.#depth,
      push: event => this.#push(event),
      collect: run => {
        // The event's handlers run one deeper than the call to `runEvent`.
        const open = { depth: this.#depth + 1, effects: [] };
        this.#open.push(open);

        try {
          return { result: run(), effects: open.effects };
        } finally {
          this.#open.pop();
        }
      },
    };
  }

  /** Ends a step, and returns its events. The next step starts where this one ends. */
  take(): StepTrace {
    this.#poll();
    const kept = battleLineFlags(this.#battle.log);
    // How many kept lines come before each raw position.
    const before = [0];

    for (const k of kept) {
      before.push((before.at(-1) as number) + (k ? 1 : 0));
    }

    const base = before[this.#start] as number;
    const events = this.#events.map(({ raw, ...event }) => ({
      ...event,
      at: (before[raw] as number) - base,
    }));
    const step = { events, quiet: this.#quiet };
    this.#events = [];
    this.#quiet = 0;
    this.#seen.clear();
    this.#seenUnnamed = 0;
    this.#rolls = 0;
    this.#lastOrder = '';
    this.#start = this.#battle.log.length;
    return step;
  }

  #push(event: TraceEvent) {
    this.#events.push({ ...event, raw: this.#battle.log.length });
  }

  /** Notes ties and targets named since last time. */
  #poll() {
    for (const [id, value] of Object.entries(this.#names.named)) {
      if (!this.#seen.has(id)) {
        this.#seen.add(id);
        this.#push({ kind: 'named', at: 0, id, value });
      }
    }

    while (this.#seenUnnamed < this.#names.unnamed.length) {
      const { event, order } = this.#names.unnamed[this.#seenUnnamed] as {
        event: string;
        order: string[];
      };
      this.#push({ kind: 'unnamed', at: 0, event, order });
      this.#seenUnnamed += 1;
    }
  }

  #watchNumbers() {
    const battle = this.#battle;
    wrapMethod(battle.prng, 'random', (random, [from, to]) => {
      this.#poll();
      const { source } = this.#names;
      const result = random(from, to) as number;
      const possible = possibleResults(from as number | undefined, to as number | undefined);
      let roll = null;
      let stack = null;

      if (source === 'roll') {
        roll = this.#rolls;
        this.#rolls += 1;
        stack = this.#stack();
      }

      this.#draws += 1;
      this.#push({ kind: 'draw', at: 0, source, possible, result, roll, stack });
      return result;
    });
    wrapMethod(battle, 'add', (add, args) => {
      this.#poll();
      return add(...args);
    });
  }

  /** Showdown's stack trace here, as its place in {@link stacks}. */
  #stack(): number {
    const key = JSON.stringify(showdownStack(this.#dir));
    const known = this.#stacks.get(key);

    if (known !== undefined) {
      return known;
    }

    this.#stacks.set(key, this.#stacks.size);
    return this.#stacks.size - 1;
  }

  /** The stack traces taken for rolls, in the order the rolls refer to them by. */
  get stacks(): StackFrame[][] {
    return [...this.#stacks.keys()].map(key => JSON.parse(key) as StackFrame[]);
  }

  #watchEffects() {
    watchEffects(this.#battle, {
      call: call => this.#handle(call),
      deeper: run => {
        this.#depth += 1;

        try {
          return run();
        } finally {
          this.#depth -= 1;
        }
      },
    });
  }

  /** Runs an effect's code, and keeps what it did if it did anything. */
  #handle(call: EffectCall) {
    const { effect: name, holder, event, relayed } = call;
    this.#poll();
    const battle = this.#battle;
    const before = {
      modifier: battle.event?.modifier,
      lines: battle.log.length,
      draws: this.#draws,
    };
    const result = call.run();
    const modifier = battle.event?.modifier;
    const effect: EffectTrace = {
      effect: name,
      holder: holderOf(holder),
      event,
      modifier: modifier !== undefined && modifier !== before.modifier ? in4096(modifier) : null,
      returned: result !== undefined && result !== relayed ? show(result) : null,
      wrote: battle.log.length > before.lines,
      drew: this.#draws > before.draws,
    };
    const changed =
      effect.modifier !== null || effect.returned !== null || effect.wrote || effect.drew;
    const open = this.#open.at(-1);

    if (!changed) {
      this.#quiet += 1;
    } else if (open && open.depth === this.#depth) {
      open.effects.push(effect);
    } else {
      this.#push({ kind: 'effect', at: 0, trace: effect });
    }

    return result;
  }

  #watchOrder() {
    const battle = this.#battle;
    wrapMethod(battle.queue, 'sort', (sort, args) => {
      const result = sort(...args);
      const actions = battle.queue.list
        .filter(a => a.choice === 'move' && a.pokemon)
        .map(a => ({
          who: (a.pokemon as Pokemon).getSlot(),
          move: a.move?.id ?? '',
          priority: a.priority,
          speed: a.speed,
        }));
      const text = JSON.stringify(actions);

      // The queue is sorted again before each move, usually to the same order.
      if (actions.length > 1 && text !== this.#lastOrder) {
        this.#push({ kind: 'order', at: 0, actions });
      }

      this.#lastOrder = text;
      return result;
    });
  }
}

/** Plays a recording again from its numbers, with tracing on, and checks it comes
 * out the same, as {@link replay} does. */
export function trace(showdown: Showdown, scenario: Scenario, recording: Recording): Trace {
  let tracer: Tracer | undefined;
  const steps: StepTrace[] = [];
  const different = replay(
    showdown,
    scenario,
    recording,
    (battle, names) => {
      tracer = new Tracer(battle, names, showdown.dir);
    },
    () => {
      if (!tracer) {
        throw new Error('the tracer never started');
      }

      steps.push(tracer.take());
    },
  );

  if (different) {
    throw new Error(`traced, it doesn't play the same: ${different}`);
  }

  return { showdown: recording.showdown, steps, stacks: tracer?.stacks ?? [] };
}
