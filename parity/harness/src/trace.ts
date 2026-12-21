// Plays a recording again on Showdown and writes down more than the recording keeps,
// for the parity viewer: where in the log each number was drawn and each tie was
// named, which effects did something (from effect-calls.ts), the order moves were put
// in, and each calculation step by step: damage, speed and accuracy (from damage.ts,
// speed.ts and accuracy.ts).
//
// It plays from the recording's numbers, not its seed, and checks that the battle
// comes out exactly as recorded, so the trace is certain to be of the same battle.
// Like the recorder, it only wraps methods of one battle: nothing in Showdown is
// changed. Wrapping changes nothing Showdown does either; the check would catch it.
//
// A position is the number of the step's log lines written before the event, counting
// only the lines the recording keeps. So an event at 0 came before the step's first
// line. The trace's shapes are in scenario.ts, since the Rust side reads them too.

import { watchAccuracy } from './accuracy.ts';
import { watchDamage } from './damage.ts';
import { watchEffects } from './effect-calls.ts';
import type { EffectCall } from './effect-calls.ts';
import type { Names } from './names.ts';
import { battleLineFlags, difference, possibleResults, Session } from './recorder.ts';
import type {
  Choices,
  EffectTrace,
  Recording,
  Scenario,
  StepTrace,
  Trace,
  TraceEvent,
} from './scenario.ts';
import type { Battle, Pokemon, Showdown } from './showdown.ts';
import { watchSpeed } from './speed.ts';
import { in4096, wrap } from './calculation.ts';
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

  constructor(battle: Battle, names: Names) {
    this.#battle = battle as Traced;
    this.#names = names;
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

  /** Ends a step whose log started at `start`, and returns its events. */
  take(start: number): StepTrace {
    this.#poll();
    const kept = battleLineFlags(this.#battle.log);
    // How many kept lines come before each raw position.
    const before = [0];

    for (const k of kept) {
      before.push((before.at(-1) as number) + (k ? 1 : 0));
    }

    const base = before[start] as number;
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
    wrap(battle.prng, 'random', (random, [from, to]) => {
      this.#poll();
      const { source } = this.#names;
      const result = random(from, to) as number;
      const possible = possibleResults(from as number | undefined, to as number | undefined);
      let roll = null;

      if (source === 'roll') {
        roll = this.#rolls;
        this.#rolls += 1;
      }

      this.#draws += 1;
      this.#push({ kind: 'draw', at: 0, source, possible, result, roll });
      return result;
    });
    wrap(battle, 'add', (add, args) => {
      this.#poll();
      return add(...args);
    });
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
    wrap(battle.queue, 'sort', (sort, args) => {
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
 * out the same. */
export function trace(showdown: Showdown, scenario: Scenario, recording: Recording): Trace {
  const numbers = recording.steps.flatMap(step => step.numbers)[Symbol.iterator]();
  let tracer: Tracer | undefined;
  // A different seed, so that a number from the wrong place can't go unnoticed.
  const session = new Session(
    showdown,
    { ...scenario, seed: 'sodium,0' },
    numbers,
    (battle, names) => {
      tracer = new Tracer(battle, names);
    },
  );
  // TypeScript can't see that the session's constructor calls the function above.
  const traced: Tracer | undefined = tracer;

  if (!traced) {
    throw new Error('the tracer never started');
  }

  const steps: StepTrace[] = [];

  const takeStep = (choices: Choices, start: number) => {
    // Before the session's take, which forgets the step's names.
    const events = traced.take(start);
    const step = session.take(choices);
    const expected = recording.steps[steps.length];
    const different = difference(expected, step, `/steps/${steps.length}`);

    if (different) {
      throw new Error(`traced, it doesn't play the same: ${different}`);
    }

    steps.push(events);
  };

  takeStep({}, 0);

  for (const choices of scenario.choices) {
    const start = session.battle.log.length;
    session.choose(choices);
    takeStep(choices, start);
  }

  if (!numbers.next().done) {
    throw new Error('traced, it left recorded numbers unused');
  }

  return { showdown: recording.showdown, steps };
}
