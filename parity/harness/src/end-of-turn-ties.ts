// Names the ties at the end of a turn (Showdown's Residual event), step by step, for
// event-ties.ts.
//
// Showdown runs every end-of-turn handler from one list sorted by speed, ordered first by
// its number for the step each runs in, so the engine names each step's ties after that
// number: "t3:end-5:effect-order", or "t3:end:effect-order" for a handler with none. Each
// step is counted as the list is sorted, whether or not it ties. As the handlers run, the
// step being run is kept in moments.ts, so a tie inside one, such as in the Damage it
// deals, is named after the step rather than the moment.
//
// A Pokémon that fainted during the turn stays in its slot until the end of it, so Showdown
// sorts its handlers with the rest, then skips each one as it comes to it, unless it's a
// slot condition's (`fieldEvent` in sim/battle.ts). Those handlers are left out here: they
// never act, so where they fall in the shuffle changes nothing in the battle, and the engine
// doesn't gather them. A tied group is named only if at least two handlers in it run, and a
// step is counted only if one in it runs, as the engine counts only the steps it gathers.
// The order of the handlers that run is still a fair shuffle, since a fair shuffle of a group
// is a fair shuffle of any part of it.
//
// The only sign of which step Showdown is on is that it takes handlers off the front of the
// list as it runs them, so the list's `shift` is replaced to watch that.

import type { Moments } from './moments.ts';
import type { NamedRolls } from './named-rolls.ts';
import type { Handler } from './showdown.ts';
import type { Sorting } from './tie-sorting.ts';
import { describe, isPokemon, orderOf, stepOf } from './tie-values.ts';

/**
 * Whether Showdown will run a handler at the end of the turn: not if its holder has fainted,
 * unless it's a slot condition's, which acts on whoever is in the slot.
 *
 * @remarks
 * When the list is sorted, `fainted` means fainted before the end of the turn began, since
 * Showdown deals with faints after every action. A Pokémon that faints during the end of the
 * turn is still counted, as the engine also gathers its handlers then skips them.
 */
const runs = (h: Handler) =>
  !(isPokemon(h.effectHolder) && h.effectHolder.fainted) || h.state?.isSlotCondition === true;

/** Each step of the end of a turn is named by Showdown's number for it. */
export function endOfTurnSorting(moments: Moments, rolls: NamedRolls): Sorting {
  const names = new Map<string, string>();
  const done = new Set<string>();
  return {
    prepare: list => {
      const handlers = list as Handler[];

      for (const step of new Set(handlers.filter(runs).map(stepOf))) {
        names.set(step, moments.numbered(step, 'effect-order'));
      }

      // Showdown takes effects off the front of this list as it runs them, which is the
      // only sign of which step it's on.
      handlers.shift = () => {
        const next = Array.prototype.shift.call(handlers) as Handler | undefined;

        if (next) {
          moments.enterStep(stepOf(next));
        }

        return next;
      };
    },
    tie: (list, start, end) => {
      const handlers = list as Handler[];
      const step = stepOf(handlers[start] as Handler);

      // A group with fewer than two handlers that run settles nothing the engine rolls
      // for, but another group in the same step still might.
      if (done.has(step) || handlers.slice(start, end).filter(runs).length < 2) {
        return;
      }

      done.add(step);
      const group = handlers.filter(h => stepOf(h) === step && runs(h));
      rolls.set(names.get(step) as string, orderOf(group), `Residual ${step}`, group.map(describe));
    },
  };
}
