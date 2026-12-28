// Follows the moves being used in one battle, for names.ts: each use's name, counted per
// Pokémon and move in a turn ("p1a:bulletseed#2"), and the stage of the use it's at, such as
// its second hit or after its last, which the names of ties in the use are made from.
//
// It wraps Showdown's `runMove`, `useMove`, `trySpreadMoveHit`, `hitStepMoveHitLoop`,
// `spreadMoveHit`, and `eachEvent` for the check for waiting effects that follows each hit,
// and keeps the stack of uses, the last use and the hit loop in moments.ts, where the
// events' part reads them. Its `eachEvent` wrapper has to go on after event-ties.ts's, so it
// runs outside it: it sets the stage "after-hits" before that names the check.
//
// Future Sight lands at the end of a later turn without being used, so its hit is named as
// another use of the move by the position its user was in when it used it. Random targets
// picked as a move is run or used are named by random-targets.ts, through its hooks.

import { wrapCall } from './method-wrap.ts';
import type { Moments, Use } from './moments.ts';
import { useName } from './moments.ts';
import type { RandomTargets } from './random-targets.ts';
import type { ActiveMove, Battle, Pokemon } from './showdown.ts';

/** Follows the moves being used in one battle. */
export class MoveUses {
  #battle: Battle;

  #moments: Moments;

  #targets: RandomTargets;

  /** The use whose hit just did something, so the check after it isn't after its hits. */
  #afterHit: Use | null = null;

  constructor(battle: Battle, moments: Moments, targets: RandomTargets) {
    this.#battle = battle;
    this.#moments = moments;
    this.#targets = targets;
  }

  /**
   * Wraps `runMove`, `useMove`, `trySpreadMoveHit`, `hitStepMoveHitLoop`, `spreadMoveHit` and
   * `eachEvent`.
   */
  watch() {
    const battle = this.#battle;
    const moments = this.#moments;
    wrapCall(battle.actions, 'runMove', (run, move: never, user: Pokemon, targetLoc: number) => {
      // A move can be used inside another one, through Dancer.
      const last = moments.lastUse;
      moments.lastUse = null;

      try {
        return this.#targets.runningMove(user, move, targetLoc, run);
      } finally {
        moments.lastUse = last;
      }
    });

    wrapCall(battle.actions, 'useMove', (run, move: never, user: Pokemon, options?: never) => {
      const { id, target: kind } = battle.dex.moves.get(move);
      const slot = user.getSlot();
      const n = moments.count(`${slot}:${id}`);
      const use: Use = { user: slot, move: id, name: useName(slot, id, n), stage: null };
      const target = (options as { target?: unknown } | undefined)?.target;
      this.#targets.used(use, kind, target);

      try {
        return moments.whileUsing(use, run);
      } finally {
        moments.lastUse = use;
      }
    });

    // Future Sight lands at the end of a turn without being used. Its hit is named as a
    // use by the position its user was in when it used it, Showdown's `sourceSlot`, and
    // not after the end-of-turn step it lands in.
    wrapCall(
      battle.actions,
      'trySpreadMoveHit',
      (run, _targets: never, _user: never, move: never, notActive?: boolean) => {
        const slot = battle.effectState.sourceSlot;

        if (!notActive || slot === undefined) {
          return run();
        }

        const { id } = move as ActiveMove;
        const n = moments.count(`${slot}:${id}`);
        return moments.whileUsing(
          { user: slot, move: id, name: useName(slot, id, n), stage: null },
          run,
        );
      },
    );

    wrapCall(battle.actions, 'hitStepMoveHitLoop', run => {
      const before = moments.hitLoop;
      const use = moments.use ?? null;
      moments.hitLoop = use;

      try {
        return run();
      } finally {
        moments.hitLoop = before;

        if (use) {
          use.stage = null;
        }
      }
    });

    wrapCall(
      battle.actions,
      'spreadMoveHit',
      (
        run,
        _targets: never,
        _user: never,
        move: never,
        _data: never,
        secondary: never,
        self: never,
      ) => {
        const { use } = moments;
        const { multihit, hit } = move as ActiveMove & { hit?: number };

        // It's also used for side effects and effects on the user, which aren't hits.
        if (use && !secondary && !self) {
          use.stage = multihit ? `hit${hit ?? 1}` : null;
        }

        const result = run() as [unknown[], unknown];

        // After a hit that did nothing to anyone, Showdown stops without checking.
        if (use && !secondary && !self && result[0].some(d => d !== false)) {
          this.#afterHit = use;
        }

        return result;
      },
    );

    // Showdown checks for waiting effects after each hit, and once more after the last.
    wrapCall(battle, 'eachEvent', (run, event: string) => {
      const { use } = moments;

      if (event === 'Update' && use) {
        if (this.#afterHit === use) {
          this.#afterHit = null;
        } else if (moments.hitLoop === use) {
          use.stage = 'after-hits';
        }
      }

      return run();
    });
  }
}
