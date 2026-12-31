// Watches every way Showdown runs an effect's code in one battle, for the tracer
// (trace.ts), which decides what to keep.
//
// There are three:
// - `runEvent` asks every effect in play about an event, such as `ModifyDamage`.
// - `singleEvent` runs one effect's handler, such as Drizzle's when its holder switches
//   in. The end of the turn uses it too, for each effect in order.
// - A few callbacks are called straight from the effect's data: `basePowerCallback` and
//   others like it on a move, and `durationCallback` on a condition.
//
// The last kind has no method to wrap, so the battle is given its own view of Showdown's
// dex, in which those callbacks are watched. The dex itself is shared between battles, and
// isn't changed. Showdown calls `basePowerCallback` in two more places, to show the power
// of Return and similar moves in a request. Those don't come from the battle's copy of a
// move, so they aren't seen.
//
// Effects are named by who owns the function that ran (effects.ts), so that the names are
// the ones coverage uses. Showdown's own idea of an effect differs: to it, Tailwind on a
// side is a condition, though the code is part of the move.

import type { Traced } from './calculation.ts';
import { callbackOwners } from './effects.ts';
import { wrapMethod } from './method-wrap.ts';
import type { Dex, Effect, Pokemon, Side } from './showdown.ts';

type Callback = (...args: unknown[]) => unknown;

/** One run of an effect's code. */
export interface EffectCall {
  /** Such as `ability:drizzle`. */
  effect: string;
  /** The Pokémon, side or field that has the effect, or that the event is about. */
  holder: unknown;
  /** Showdown's event, such as `ModifyDamage`, or the callback's name. */
  event: string;
  /** The first thing the code is given, which is the value it may change, if any. */
  relayed: unknown;
  run(): unknown;
}

/** What's done with the effects' code as it runs. */
export interface Watcher {
  /** Runs an effect's code, and gives back its result. */
  call(call: EffectCall): unknown;
  /** Runs something one level deeper in events. */
  deeper(run: () => unknown): unknown;
}

/** The parts of a condition that say when it's asked how long it lasts. */
interface Condition extends Effect {
  durationCallback?: Callback;
  onSideStart?: unknown;
  onFieldStart?: unknown;
}

/** The parts of Showdown's dex that a battle gets its effects from. */
interface BattleDex extends Dex {
  getActiveMove(move: unknown): Record<string, unknown> & { id: string };
  conditions: { getByID(id: string): Condition };
}

/**
 * Callbacks that Showdown calls straight from a move. The first argument is the user.
 *
 * They're all the `move.*Callback` calls in Showdown's `sim/battle.ts`,
 * `sim/battle-actions.ts` and `sim/battle-queue.ts`. One that a later version adds has to
 * be added here too: nothing fails without it, but its effects aren't shown.
 */
const MOVE_CALLBACKS = [
  'basePowerCallback',
  'beforeMoveCallback',
  'beforeTurnCallback',
  'damageCallback',
  'priorityChargeCallback',
];

/**
 * Names the effect whose code is running, from the function and what Showdown says the effect
 * is. Code that isn't in an effect's data, such as a rule's, is named as Showdown names it.
 */
export function effectNamer(dex: Pick<Dex, 'data'>) {
  const owners = callbackOwners(dex);

  return (callback: unknown, { id, effectType }: Pick<Effect, 'id' | 'effectType'>): string => {
    const names = owners.get(callback) ?? [];
    // Two effects can share a function.
    const own = names.find(name => name.slice(name.indexOf(':') + 1) === id);
    return own ?? names[0] ?? `${effectType.toLowerCase()}:${id}`;
  };
}

/** Watches every effect's code that Showdown runs in a battle. */
export function watchEffects(battle: Traced, watcher: Watcher) {
  const dex = battle.dex as unknown as BattleDex;
  const nameOf = effectNamer(dex);

  /**
   * Callbacks that are already watched, so that none is watched twice: Showdown copies
   * moves, and finds a spread move's handlers with a call for each target inside another.
   */
  const watched = new WeakSet<Callback>();

  wrapMethod(battle, 'runEvent', (run, args) => watcher.deeper(() => run(...args)));

  wrapMethod(battle, 'findEventHandlers', (find, args) => {
    const handlers = find(...args) as {
      callback?: unknown;
      effect: Effect;
      effectHolder: unknown;
    }[];
    const event = args[1] as string;

    for (const handler of handlers) {
      const callback = handler.callback as Callback;

      if (typeof callback === 'function' && !watched.has(callback)) {
        const effect = nameOf(callback, handler.effect);
        const holder = handler.effectHolder;

        const watch = function watch(this: unknown, ...a: unknown[]) {
          const run = () => callback.apply(this, a);
          return watcher.call({ effect, holder, event, relayed: a[0], run });
        };

        watched.add(watch);
        // Each handler is a new object, made for this call, so changing it is safe.
        handler.callback = watch;
      }
    }

    return handlers;
  });

  wrapMethod(battle, 'singleEvent', (single, args) => {
    const [event, effect, state, holder, source, sourceEffect, relayed, custom] = args as [
      string,
      Effect & Record<string, unknown>,
      unknown,
      unknown,
      unknown,
      unknown,
      unknown,
      unknown,
    ];
    const callback = custom ?? effect[`on${event}`];

    if (typeof callback !== 'function') {
      return single(...args);
    }

    // A move's secondary effect is run without saying whose it is, except as the source.
    const named = effect.effectType ? effect : ((sourceEffect as Effect | null) ?? effect);
    const name = nameOf(callback, named);

    // Handed over as a custom callback, so that Showdown still decides whether it runs.
    function watch(this: unknown, ...a: unknown[]) {
      const run = () => (callback as Callback).apply(this, a);
      return watcher.deeper(() =>
        watcher.call({ effect: name, holder, event, relayed: a[0], run }),
      );
    }

    return single(event, effect, state, holder, source, sourceEffect, relayed, watch);
  });

  /** A callback that's called straight from an effect's data, watched. */
  const direct = (
    callback: Callback,
    event: string,
    effect: Effect,
    holderOf: (first: unknown) => unknown,
  ): Callback => {
    if (watched.has(callback)) {
      return callback;
    }

    const name = nameOf(callback, effect);

    function watch(this: unknown, ...a: unknown[]) {
      const run = () => callback.apply(this, a);
      const holder = holderOf(a[0]);
      return watcher.deeper(() =>
        watcher.call({ effect: name, holder, event, relayed: undefined, run }),
      );
    }

    watched.add(watch);
    return watch;
  };

  const conditions = new Map<string, Condition>();
  const ownConditions = Object.assign(Object.create(dex.conditions) as BattleDex['conditions'], {
    getByID(id: string) {
      const shared = dex.conditions.getByID(id);

      if (!shared.durationCallback) {
        return shared;
      }

      const known = conditions.get(id);

      if (known) {
        return known;
      }

      // A side's or the field's condition is asked with a Pokémon, but isn't on it.
      const holderOf = (first: unknown) => {
        if (shared.onFieldStart) {
          return null;
        }

        return shared.onSideStart ? (first as { side: Side }).side : first;
      };

      const own = Object.assign(Object.create(Object.getPrototypeOf(shared) as object), shared, {
        durationCallback: direct(shared.durationCallback, 'durationCallback', shared, holderOf),
      }) as Condition;
      conditions.set(id, own);
      return own;
    },
  });

  const ownDex = Object.assign(Object.create(dex) as BattleDex, {
    conditions: ownConditions,
    getActiveMove(move: unknown) {
      const active = dex.getActiveMove(move);

      for (const name of MOVE_CALLBACKS) {
        const callback = active[name];

        if (typeof callback === 'function') {
          active[name] = direct(
            callback as Callback,
            name,
            { ...(active as unknown as Effect), effectType: 'Move' },
            user => user as Pokemon,
          );
        }
      }

      return active;
    },
  });
  Object.assign(battle, { dex: ownDex });
  Object.assign(battle.actions, { dex: ownDex });
}
