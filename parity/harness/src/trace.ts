// Plays a recording again on Showdown and writes down more than the recording keeps,
// for the parity viewer: where in the log each number was drawn and each tie was
// named, which effects did something, the order moves were put in, and each damage
// calculation step by step.
//
// It plays from the recording's numbers, not its seed, and checks that the battle
// comes out exactly as recorded, so the trace is certain to be of the same battle.
// Like the recorder, it only wraps methods of one battle: nothing in Showdown is
// changed. Wrapping changes nothing Showdown does either; the check would catch it.
//
// A position is the number of the step's log lines written before the event, counting
// only the lines the recording keeps. So an event at 0 came before the step's first
// line.

import { battleLineFlags, difference, possibleResults, Session } from './recorder.ts';
import type { Names } from './names.ts';
import type { Choices, Recording, RollValue, Scenario } from './scenario.ts';
import type { Battle, Pokemon, Showdown } from './showdown.ts';

/** What an effect's handler did. Handlers that did none of these aren't kept. */
export interface EffectTrace {
  /** Such as `item:lifeorb` or `condition:tailwind`. */
  effect: string;
  /** Where its holder is, such as `p1a`; `p1` for a side; null for the field. */
  holder: string | null;
  /** Showdown's event, such as `ModifyDamage`. */
  event: string;
  /** The event's modifier once the handler had run, in 4096ths, if it changed it. */
  modifier: number | null;
  /** What it returned, as JSON, if that was something new. */
  returned: string | null;
  /** Whether it wrote to the log. */
  wrote: boolean;
  /** Whether it drew a number. */
  drew: boolean;
}

/** One step of a damage calculation. */
export interface DamageStep {
  /** Such as `base-power` or `final`. The engine uses the same names. */
  name: string;
  /** The value going in, where the step changes one. */
  from: number | null;
  /** The value coming out. Usually a number, but Showdown sometimes gives `false`. */
  to: number | boolean | null;
  /** The multiplier, in 4096ths, for steps that multiply. */
  modifier: number | null;
  /** A stat stage, or for `type`, how many times damage was doubled (negative: halved). */
  stage: number | null;
  /** Effects that changed this step. */
  effects: EffectTrace[];
}

/** One move in the order Showdown put them in. */
export interface ActionTrace {
  who: string;
  move: string;
  /** With any fraction for going first or last, such as Quick Claw's 0.1. */
  priority: number;
  speed: number;
}

/** A damage calculation. */
export interface DamageTrace {
  user: string;
  move: string;
  target: string;
  /** False or null when the move did nothing to this target. */
  result: number | boolean | null;
  crit: boolean;
  steps: DamageStep[];
  /** Whether each step starts where the last one ended, and the last gives the result. */
  adds_up: boolean;
}

/** Something that happened during a step, at a position in its log. */
export type TraceEvent =
  | {
      kind: 'draw';
      at: number;
      /** What the number was for: a roll the engine makes too, or a tie or target. */
      source: 'roll' | 'tie' | 'target';
      possible: number;
      result: number;
      /** For a roll, its place in the step's rolls. */
      roll: number | null;
    }
  | { kind: 'named'; at: number; id: string; value: RollValue }
  | { kind: 'unnamed'; at: number; event: string; order: string[] }
  | { kind: 'effect'; at: number; trace: EffectTrace }
  | { kind: 'order'; at: number; actions: ActionTrace[] }
  /** Placed where the calculation ended. */
  | { kind: 'damage'; at: number; trace: DamageTrace };

/** One step's events. */
export interface StepTrace {
  events: TraceEvent[];
  /** Handler calls that changed nothing, and so weren't kept. */
  quiet: number;
}

/** A recording, traced. */
export interface Trace {
  /** The Showdown commit it was traced on. */
  showdown: string;
  steps: StepTrace[];
}

/** Damage-calculation events and what each step is called. */
const DAMAGE_EVENTS: Record<string, string> = {
  ModifyCritRatio: 'crit-stage',
  BasePower: 'base-power',
  ModifyAtk: 'attack',
  ModifySpA: 'attack',
  ModifyDef: 'defence',
  ModifySpD: 'defence',
  WeatherModifyDamage: 'weather',
  ModifySTAB: 'stab',
  ModifyDamage: 'final',
};

/** `battle.modify` calls made by the damage calculation itself, by the step before. */
const MODIFY_AFTER: Record<string, string> = {
  'add-2': 'spread',
  stab: 'stab',
  type: 'burn',
  final: 'protect',
};

/** The parts of Showdown that tracing touches, beyond what `showdown.ts` describes. */
interface Internals {
  log: string[];
  event: { modifier: number } | null;
  sides: { pokemon: Pokemon[] }[];
}

interface Handler {
  callback?: unknown;
  effect: { id: string; effectType: string };
  effectHolder: unknown;
}

/** A damage calculation in progress. */
interface Frame {
  depth: number;
  user: string;
  move: string;
  target: string;
  steps: DamageStep[];
  /** A step whose value out is only known from what goes into the next one. */
  pending: DamageStep | null;
  /** The last step that `battle.modify` calls can follow. */
  after: string | null;
  /** The same-type bonus, from its event, until the bonus is applied. */
  stab: { modifier: number | null; effects: EffectTrace[] } | null;
}

/** An event being traced inside a damage calculation. */
interface Open {
  depth: number;
  effects: EffectTrace[];
}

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

const effectName = ({ id, effectType }: Handler['effect']) =>
  `${effectType === 'Move' ? 'move' : effectType.toLowerCase()}:${id}`;

/** A modifier as Showdown keeps it: in 4096ths. */
const in4096 = (modifier: number) => Math.trunc(modifier * 4096 + 0.5);

/** A value as JSON, or a note for one that can't be shown that way. */
function show(value: unknown): string {
  if (value === null || ['number', 'boolean', 'string'].includes(typeof value)) {
    return JSON.stringify(value);
  }

  return `(${typeof value})`;
}

const asNumber = (value: unknown) => (typeof value === 'number' ? value : null);

/** Replaces a method with one that calls `f`, which calls the original. */
function wrap(
  owner: object,
  method: string,
  f: (original: (...args: unknown[]) => unknown, args: unknown[]) => unknown,
) {
  const methods = owner as Record<string, (...args: unknown[]) => unknown>;
  const original = methods[method];

  if (!original) {
    throw new Error(`Showdown has no ${method}`);
  }

  methods[method] = (...args) => f((...a) => original.apply(owner, a), args);
}

/** Gives a step waiting for its value the value going into the next one. */
function fill(frame: Frame, value: number | null) {
  const { pending } = frame;

  if (pending) {
    pending.to = value;
    Object.assign(frame, { pending: null });
  }
}

/** Watches one battle and collects its events, step by step. */
class Tracer {
  #battle: Battle & Internals;

  #names: Names;

  #events: (TraceEvent & { raw: number })[] = [];

  #quiet = 0;

  #seen = new Set<string>();

  #seenUnnamed = 0;

  #rolls = 0;

  #draws = 0;

  /** How deep in `runEvent` calls Showdown is. */
  #depth = 0;

  #frames: Frame[] = [];

  #open: Open[] = [];

  #lastOrder = '';

  constructor(battle: Battle, names: Names) {
    this.#battle = battle as Battle & Internals;
    this.#names = names;
    this.#watchNumbers();
    this.#watchEffects();
    this.#watchDamage();
    this.#watchOrder();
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
    const battle = this.#battle;
    wrap(battle, 'runEvent', (run, args) => {
      this.#depth += 1;

      try {
        return this.#runEvent(run, args);
      } finally {
        this.#depth -= 1;
      }
    });
    wrap(battle, 'findEventHandlers', (find, args) => {
      const handlers = find(...args) as Handler[];
      const event = args[1] as string;

      for (const handler of handlers) {
        if (typeof handler.callback === 'function') {
          const callback = handler.callback as (...a: unknown[]) => unknown;
          const handle = (that: unknown, a: unknown[]) =>
            this.#handle(handler, event, () => callback.apply(that, a), a[0]);
          // Each handler is a new object, made for this call, so changing it is safe.
          Object.assign(handler, {
            callback(this: unknown, ...a: unknown[]) {
              return handle(this, a);
            },
          });
        }
      }

      return handlers;
    });
  }

  /** Runs a handler, and keeps what it did if it did anything. */
  #handle(handler: Handler, event: string, run: () => unknown, relayed: unknown) {
    this.#poll();
    const battle = this.#battle;
    const before = {
      modifier: battle.event?.modifier,
      lines: battle.log.length,
      draws: this.#draws,
    };
    const result = run();
    const modifier = battle.event?.modifier;
    const effect: EffectTrace = {
      effect: effectName(handler.effect),
      holder: holderOf(handler.effectHolder),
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

  /** A `runEvent` call, which is a damage step if a calculation made it directly. */
  #runEvent(run: (...a: unknown[]) => unknown, args: unknown[]) {
    const [event, , , , relayed] = args as [string, unknown, unknown, unknown, unknown];
    const frame = this.#frames.at(-1);
    const name = DAMAGE_EVENTS[event];

    if (!frame || !name || this.#depth !== frame.depth + 1) {
      return run(...args);
    }

    const open: Open = { depth: this.#depth, effects: [] };
    this.#open.push(open);
    let result;

    try {
      result = run(...args);
    } finally {
      this.#open.pop();
    }

    const last = open.effects.findLast(e => e.modifier !== null);
    const modifier = last ? last.modifier : null;

    if (name === 'stab') {
      // The bonus is applied by the `battle.modify` call that follows.
      frame.stab = {
        modifier: asNumber(result) === null ? null : in4096(result as number),
        effects: open.effects,
      };
      frame.after = 'stab';
      return result;
    }

    fill(frame, asNumber(relayed));
    frame.steps.push({
      name,
      from: asNumber(relayed),
      to: typeof result === 'boolean' ? result : asNumber(result),
      modifier,
      stage: null,
      effects: open.effects,
    });
    frame.after = name;
    return result;
  }

  #watchDamage() {
    const battle = this.#battle;
    const actions = battle.actions as object;
    wrap(actions, 'getDamage', (getDamage, args) => {
      const [user, target, move] = args as [
        Pokemon,
        Pokemon & { getMoveHitData(m: unknown): { crit?: boolean } },
        unknown,
      ];
      const frame: Frame = {
        depth: this.#depth,
        user: user.getSlot(),
        move:
          typeof move === 'object' && move !== null ? (move as { id: string }).id : String(move),
        target: target.getSlot(),
        steps: [],
        pending: null,
        after: null,
        stab: null,
      };
      this.#frames.push(frame);
      let result;

      try {
        result = getDamage(...args);
      } finally {
        this.#frames.pop();
      }

      // A move that doesn't do damage, such as Nasty Plot, gives nothing.
      if (result !== undefined) {
        this.#endDamage(
          frame,
          result as number | boolean | null,
          Boolean(target.getMoveHitData(move)?.crit),
        );
      }

      return result;
    });
    wrap(actions, 'modifyDamage', (modifyDamage, args) => {
      const frame = this.#frames.at(-1);

      if (frame && this.#depth === frame.depth) {
        const base = args[0] as number;
        frame.steps.push(
          { name: 'base-damage', from: null, to: base, modifier: null, stage: null, effects: [] },
          { name: 'add-2', from: base, to: base + 2, modifier: null, stage: null, effects: [] },
        );
        frame.after = 'add-2';
      }

      return modifyDamage(...args);
    });
    wrap(battle, 'modify', (modify, args) => {
      const result = modify(...args) as number;
      const frame = this.#frames.at(-1);
      const name = frame?.after ? MODIFY_AFTER[frame.after] : undefined;

      if (frame && name && this.#depth === frame.depth) {
        const [value, numerator, denominator = 1] = args as [number, number | number[], number?];
        const [n, d] = Array.isArray(numerator)
          ? (numerator as [number, number])
          : [numerator, denominator];
        fill(frame, value);
        const { stab } = frame;
        frame.steps.push({
          name,
          from: value,
          to: result,
          modifier: name === 'stab' && stab ? stab.modifier : Math.trunc((n * 4096) / d),
          stage: null,
          effects: name === 'stab' && stab ? stab.effects : [],
        });
        frame.after = null;
      }

      return result;
    });
    wrap(battle, 'randomizer', (randomizer, args) => {
      const result = randomizer(...args) as number;
      const frame = this.#frames.at(-1);

      if (frame && this.#depth === frame.depth) {
        const input = args[0] as number;
        const last = frame.steps.at(-1);

        // The critical hit multiplies without a call to see, between the weather and here.
        if (last && last.to !== input) {
          frame.steps.push({
            name: 'crit',
            from: asNumber(last.to),
            to: input,
            modifier: null,
            stage: null,
            effects: [],
          });
        }

        frame.steps.push({
          name: 'random',
          from: input,
          to: result,
          modifier: null,
          stage: null,
          effects: [],
        });
        frame.after = 'random';
      }

      return result;
    });

    for (const side of battle.sides) {
      for (const pokemon of side.pokemon) {
        this.#watchPokemon(pokemon);
      }
    }
  }

  #watchPokemon(pokemon: Pokemon) {
    wrap(pokemon, 'calculateStat', (calculate, args) => {
      const result = calculate(...args) as number;
      const frame = this.#frames.at(-1);

      if (frame && this.#depth === frame.depth) {
        const [stat, stage] = args as [string, number];
        const name = frame.steps.some(s => s.name === 'attack-stat')
          ? 'defence-stat'
          : 'attack-stat';
        const from = pokemon.storedStats[stat] ?? null;
        frame.steps.push({ name, from, to: result, modifier: null, stage, effects: [] });
      }

      return result;
    });
    wrap(pokemon, 'runEffectiveness', (run, args) => {
      const result = run(...args) as number;
      const frame = this.#frames.at(-1);

      if (frame && this.#depth === frame.depth && frame.steps.some(s => s.name === 'random')) {
        const last = frame.steps.at(-1);
        // How much it changes is only seen in what goes into the next step.
        const step = {
          name: 'type',
          from: asNumber(last?.to),
          to: null,
          modifier: null,
          stage: result,
          effects: [],
        };
        frame.steps.push(step);
        frame.pending = step;
        frame.after = 'type';
      }

      return result;
    });
  }

  #endDamage(frame: Frame, result: number | boolean | null, crit: boolean) {
    fill(frame, asNumber(result));
    const last = frame.steps.at(-1);

    // At least 1, and Showdown's 16-bit truncation.
    if (
      typeof result === 'number' &&
      last &&
      last.to !== result &&
      frame.steps.some(s => s.name === 'base-damage')
    ) {
      frame.steps.push({
        name: 'minimum',
        from: asNumber(last.to),
        to: result,
        modifier: null,
        stage: null,
        effects: [],
      });
    }

    this.#push({
      kind: 'damage',
      at: 0,
      trace: {
        user: frame.user,
        move: frame.move,
        target: frame.target,
        result,
        crit,
        steps: frame.steps,
        adds_up: addsUp(frame.steps, result),
      },
    });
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

/** Whether each step of the damage itself starts where the one before ended, and the
 * last ends at the result. Every step after the base damage has to say what went in,
 * so one that lost track of it doesn't pass unnoticed. */
export function addsUp(steps: DamageStep[], result: number | boolean | null): boolean {
  const start = steps.findIndex(s => s.name === 'base-damage');

  if (start < 0 || typeof result !== 'number') {
    return true;
  }

  const chain = steps.slice(start);

  for (let i = 1; i < chain.length; i += 1) {
    const { from } = chain[i] as DamageStep;

    if (from === null || from !== (chain[i - 1] as DamageStep).to) {
      return false;
    }
  }

  return chain.at(-1)?.to === result;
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
