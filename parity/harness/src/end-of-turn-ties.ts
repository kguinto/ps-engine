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
// The only sign of which step Showdown is on is that it takes handlers off the front of the
// list as it runs them, so the list's `shift` is replaced to watch that.

import type { Moments } from './moments.ts';
import type { NamedRolls } from './named-rolls.ts';
import type { Handler } from './showdown.ts';
import type { Sorting } from './tie-sorting.ts';
import { describe, orderOf, stepOf } from './tie-values.ts';

/** Each step of the end of a turn is named by Showdown's number for it. */
export function endOfTurnSorting(moments: Moments, rolls: NamedRolls): Sorting {
  const names = new Map<string, string>();
  const done = new Set<string>();
  return {
    prepare: list => {
      const handlers = list as Handler[];

      for (const step of new Set(handlers.map(stepOf))) {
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
    tie: (list, start) => {
      const handlers = list as Handler[];
      const step = stepOf(handlers[start] as Handler);

      if (done.has(step)) {
        return;
      }

      done.add(step);
      const group = handlers.filter(h => stepOf(h) === step);
      rolls.set(names.get(step) as string, orderOf(group), `Residual ${step}`, group.map(describe));
    },
  };
}
