// Names the random targets Showdown picks for moves, for names.ts, after the use each is for:
// "t3:p1a:bodyslam:target".
//
// A move with no target chosen, as from the automatic choice, has its foe picked as the
// choice is made (`resolveAction`). If that foe has fainted or left by the time the move is
// used, Showdown picks again, and keeps the first position as where the move was aimed.
// Both are named: the first pick as the target, the second as "t3:p1a:bodyslam:retarget". A
// move aimed at random that doesn't keep its target, as Outrage without Stalwart, always
// picks again as it's used, and its first pick changes nothing the engine keeps, so only the
// second is named, as the target. A spread move's pick only decides which foe the log names,
// so it's named "shown-target".
//
// A target picked before its move has started, as for a move stopped by flinching, is held
// until the move ends, and named as the use it would have been.
//
// It wraps `getRandomTarget` and `sample` itself. Its other state follows actions and moves
// through hooks that queue-ties.ts (`resolveAction`, `runAction`) and move-uses.ts
// (`runMove`, `useMove`) call from their own wrappers. It tells a pick from no pick by
// whether a number was drawn during it, which the recorder reports through `drew`.

import { wrapCall } from './method-wrap.ts';
import type { Moments, Use } from './moments.ts';
import { useName } from './moments.ts';
import type { NamedRolls } from './named-rolls.ts';
import type { Action, ActiveMove, Battle, Pokemon } from './showdown.ts';
import { isPokemon } from './tie-values.ts';

/** Moves aimed at one Pokémon, which a player chooses in doubles. */
const AIMED_AT_ONE = new Set(['normal', 'any', 'adjacentFoe']);

/** Moves whose random target only decides which name the log shows. */
const SPREAD = new Set(['allAdjacent', 'allAdjacentFoes', 'foeSide']);

/** Names the random targets of one battle's moves. */
export class RandomTargets {
  #battle: Battle;

  #moments: Moments;

  #rolls: NamedRolls;

  #drew = false;

  /** Actions whose target Showdown picked when the choice was made. */
  #randomTargets = new WeakSet<Action>();

  /** The position each action's target was picked at when the choice was made. */
  #firstPicks = new WeakMap<Action, string>();

  /** The position picked for the target as the last action was resolved. */
  #resolvedPick: string | null = null;

  #targetDrawn = false;

  #actionTargetRandom = false;

  /** Where the running action's target was picked as the choice was made, if it was. */
  #firstPick: string | null = null;

  /**
   * Whether an action is being worked out, as when choices are made, or when Encore
   * changes a foe's action inside its own move. A target picked then is the action's,
   * named when it's used (`#randomTargets`), not the move being used's.
   */
  #resolving = false;

  /**
   * Where the action whose move is running had its target picked as the choice was made,
   * if the move is aimed there (`#aimedFirstPick`), until the move is used.
   */
  #usedFirstPick: string | null = null;

  /** A target picked before the move it's for has started. */
  #early: { move: string; target: string; spread: boolean } | null = null;

  constructor(battle: Battle, moments: Moments, rolls: NamedRolls) {
    this.#battle = battle;
    this.#moments = moments;
    this.#rolls = rolls;
  }

  /** Notes that a number was drawn. */
  drew() {
    this.#drew = true;
  }

  /** Wraps `getRandomTarget` and `sample`. */
  watch() {
    const battle = this.#battle;
    wrapCall(battle, 'getRandomTarget', (run, _user: never, move: string | ActiveMove) => {
      // Champions' Curse picks a foe from inside its own code by the move's name, as
      // `getRandomTarget(source, 'Curse')`, which is named as the move's random target.
      const { id, target: kind } = battle.dex.moves.get(move);
      this.#drew = false;
      const target = this.#rolls.from('target', run);

      if (!this.#drew) {
        return target;
      }

      this.#targetDrawn = true;

      if (!isPokemon(target)) {
        return target;
      }

      const { use } = this.#moments;
      const spread = SPREAD.has(kind);

      if (this.#resolving) {
        // `resolveAction` aims the action with its first pick. Working out the action's
        // priority asks `getTarget` again, which picks again for a move aimed at random:
        // those don't change where the action is aimed.
        this.#resolvedPick ??= target.getSlot();
        return target;
      }

      if (use?.move === id) {
        this.#setTarget(use, target.getSlot(), spread);
      } else {
        this.#early = { move: id, target: target.getSlot(), spread };
      }

      return target;
    });

    // A two-turn move called by another, as by Copycat, whose target has fainted, picks
    // a foe's slot at random as it starts charging (`twoturnmove`'s `onStart`). It's
    // named as the move's random target, which it can't have picked too: that needs a
    // foe that hasn't fainted.
    wrapCall(battle, 'sample', run => {
      const { use } = this.#moments;

      if (battle.effect.id !== 'twoturnmove' || !use) {
        return run();
      }

      const picked = this.#rolls.from('target', run);

      if (isPokemon(picked)) {
        this.#setTarget(use, picked.getSlot(), false);
      }

      return picked;
    });
  }

  /** Runs Showdown's `resolveAction` for an action, noting a target it picks. */
  resolving(action: Action, run: () => unknown) {
    const aimed = Boolean(action.targetLoc);
    const resolving = this.#resolving;
    this.#targetDrawn = false;
    this.#resolvedPick = null;
    this.#resolving = true;

    try {
      const actions = run();

      if (!aimed && this.#targetDrawn) {
        this.#randomTargets.add(action);

        if (this.#resolvedPick !== null) {
          this.#firstPicks.set(action, this.#resolvedPick);
        }
      }

      return actions;
    } finally {
      this.#resolving = resolving;
    }
  }

  /** Notes, as Showdown's `runAction` starts an action, whether its target was picked. */
  running(action: Action) {
    this.#actionTargetRandom = this.#randomTargets.has(action);
    this.#firstPick = this.#firstPicks.get(action) ?? null;
  }

  /**
   * Runs Showdown's `runMove`, naming a target picked for a move stopped before it's used.
   */
  runningMove(user: Pokemon, move: never, targetLoc: number, run: () => unknown) {
    const battle = this.#battle;
    // A move can be used inside another one, through Dancer.
    const before = { early: this.#early, first: this.#usedFirstPick };
    this.#early = null;
    // Showdown's `getTarget` asks for Stalwart as `runMove` starts.
    this.#usedFirstPick = this.#aimedFirstPick(user, move);
    this.#firstPick = null;

    try {
      return run();
    } finally {
      // A move stopped before it's used, as by flinching, has still drawn its random
      // target. It's named as the use it would have been. A move called by another
      // has no id here, and the stand-in for recharging isn't a real move: neither is
      // named.
      const early = this.#early as { move?: string; target: string; spread: boolean } | null;

      // A spread move's foe picked as the choice was made is named the same way, if
      // nothing picked another since, as the engine picks the foe for the `move` line
      // as the move is aimed, before what can stop it. A move aimed at one Pokémon
      // picks nobody there, so its pick isn't named. `useMove` names either otherwise.
      const { id, target: kind } = battle.dex.moves.get(move);
      const chosen = this.#actionTargetRandom && SPREAD.has(kind) ? user.getAtLoc(targetLoc) : null;

      if (early?.move !== undefined && battle.dex.moves.get(early.move).exists) {
        const unused = this.#unusedUse(user, early.move);
        const first = early.move === id ? this.#usedFirstPick : null;
        this.#setPicks(unused, early.target, early.spread, first);
      } else if (isPokemon(chosen)) {
        this.#setTarget(this.#unusedUse(user, id), chosen.getSlot(), true);
      }

      this.#early = before.early;
      this.#usedFirstPick = before.first;
      this.#actionTargetRandom = false;
    }
  }

  /**
   * Names the target picked for a use as Showdown's `useMove` starts it, before the use
   * runs.
   *
   * @param kind - the move's target, as Showdown's data gives it
   * @param target - the target `useMove` was given, if any
   */
  used(use: Use, kind: string, target: unknown) {
    if (this.#early?.move === use.move) {
      this.#setPicks(use, this.#early.target, this.#early.spread, this.#usedFirstPick);
    } else if (this.#actionTargetRandom && isPokemon(target)) {
      this.#setTarget(use, target.getSlot(), SPREAD.has(kind));
    }

    this.#actionTargetRandom = false;
    this.#early = null;
    this.#usedFirstPick = null;
  }

  #setTarget(use: Use, target: string, spread: boolean, question?: string) {
    const id = this.#rolls.id(`${use.name}:${question ?? (spread ? 'shown-target' : 'target')}`);
    // Showdown can pick more than once; the last one counts.
    this.#rolls.named[id] = { pick: { position: target } };
  }

  /**
   * Names a target Showdown picked again as the move started, `again`: as the move's
   * target, or, if the action's first pick is where the move is aimed, as its second pick,
   * after the first.
   */
  #setPicks(use: Use, again: string, spread: boolean, first: string | null) {
    if (first === null) {
      this.#setTarget(use, again, spread);
    } else {
      this.#setTarget(use, first, false);
      this.#setTarget(use, again, false, 'retarget');
    }
  }

  /**
   * The running action's first pick, if the move is aimed where it was picked: a move
   * aimed at one Pokémon, or one aimed at random that keeps its target, as Showdown's
   * `getTarget` keeps either unless its foe has fainted or left. Others pick again
   * whatever happened, or never use the pick: a spread move's only names a foe, and a move
   * aimed at its user and partners or its own way, as Counter is, isn't aimed at it.
   */
  #aimedFirstPick(user: Pokemon, move: string): string | null {
    const { target: kind, tracksTarget } = this.#battle.dex.moves.get(move);
    const tracks = (tracksTarget ?? false) || user.hasAbility(['stalwart', 'propellertail']);

    if (AIMED_AT_ONE.has(kind) || (kind === 'randomNormal' && tracks)) {
      return this.#firstPick;
    }

    return null;
  }

  /** The use a move stopped before it's used would have been, without counting it. */
  #unusedUse(user: Pokemon, move: string): Use {
    const slot = user.getSlot();
    const n = this.#moments.peek(`${slot}:${move}`);
    return { user: slot, move, name: useName(slot, move, n), stage: null };
  }
}
