// Catches the ties Showdown shuffles as it sorts a list by speed, and hands each to whatever
// is naming that sort, for names.ts.
//
// Showdown's `speedSort` sorts, then shuffles each group of items that tied, through its
// random number generator's `shuffle`. Wrapping both shows which groups were tied once the
// whole list is in order. A part of names.ts that knows what's being sorted, such as an
// event's handlers or the queue, says so with `sortingWith` before the sort runs; a sort
// nobody announced is one an ability makes from its own code (Magician, Neutralizing Gas),
// named after the ability and its holder.
//
// Only the first sort after `sortingWith` is handled by what it was given. The numbers a
// shuffle draws are ties, not rolls, so they're marked as coming from one.

import { wrapCall } from './method-wrap.ts';
import type { Moments } from './moments.ts';
import type { NamedRolls } from './named-rolls.ts';
import type { Battle, Effect, Pokemon } from './showdown.ts';
import { effectId, isPokemon } from './tie-values.ts';

/** What to do with the next list that's sorted by speed. */
export interface Sorting {
  /** Called before sorting, to count the moments in the list. */
  prepare?: (list: unknown[]) => void;
  /**
   * Called for each group of tied items, once the whole list is in order, with every
   * group that was tied in it.
   */
  tie: (list: unknown[], start: number, end: number, groups: [number, number][]) => void;
}

/**
 * The wrapped tie handler reports a list once, however many groups were tied.
 *
 * @remarks
 * Nothing is lost: every named handler records the order of the whole list, which
 * settles every tied group in it.
 */
export function once(sorting: Sorting): Sorting {
  let done = false;
  return {
    ...sorting,
    tie: (...args) => {
      if (!done) {
        sorting.tie(...args);
      }

      done = true;
    },
  };
}

/** Sends the ties in each sort by speed of one battle to what's naming that sort. */
export class TieSorting {
  #battle: Battle;

  #moments: Moments;

  #rolls: NamedRolls;

  #sorting: Sorting | null = null;

  #shuffled: [number, number][] = [];

  constructor(battle: Battle, moments: Moments, rolls: NamedRolls) {
    this.#battle = battle;
    this.#moments = moments;
    this.#rolls = rolls;
  }

  /** Wraps Showdown's shuffle and `speedSort`. */
  watch() {
    const { prng } = this.#battle;
    wrapCall(prng, 'shuffle', (shuffle, items: never, start: number = 0, end?: number) => {
      this.#shuffled.push([start, end ?? (items as unknown[]).length]);
      return this.#rolls.from('tie', shuffle);
    });
    wrapCall(this.#battle, 'speedSort', (sort, list: never) => {
      const sorting = this.#sorting ?? this.#effectSorting(this.#battle.effect);
      this.#sorting = null;
      sorting.prepare?.(list);
      this.#shuffled = [];
      sort();

      const groups = this.#shuffled;

      for (const [start, end] of groups) {
        sorting.tie(list, start, end, groups);
      }
    });
  }

  /** Runs something whose first sort is handled by `sorting`. */
  sortingWith(sorting: Sorting, run: () => unknown) {
    this.#sorting = sorting;

    try {
      return run();
    } finally {
      this.#sorting = null;
    }
  }

  /**
   * A sort of Pokémon, named `name` as an order of positions, or listed as unnamed under
   * `event` if it has no name.
   */
  pokemonSorting(name: string | null, event: string): Sorting {
    return {
      tie: list => {
        const order = (list as Pokemon[]).map(p => p.getSlot());

        if (name) {
          this.#rolls.set(name, { order }, event, order);
        } else {
          this.#rolls.unnamed.push({ event, order });
        }
      },
    };
  }

  /** For a sort made by an ability: Magician and Neutralizing Gas. */
  #effectSorting(effect: Effect): Sorting {
    const holder = this.#battle.effectState.target;
    const user = isPokemon(holder) ? holder.getSlot() : null;
    const name = user && this.#moments.numbered(`${user}:${effectId(effect)}`, 'effect-order');
    return this.pokemonSorting(name, effect.name);
  }
}
