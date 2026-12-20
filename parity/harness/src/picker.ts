// Picks at random for making up battles, the same way every time for the same
// battle number.
//
// It uses Showdown's own random number generator, seeded from what the picks are
// for and the battle's number. These picks only choose what goes into a battle, so
// they're never recorded or given to the engine.

import type { Prng, Showdown } from './showdown.ts';

/** Picks at random, always the same way for the same battle number. */
export class Picker {
  #prng: Prng;

  constructor(showdown: Showdown, purpose: number, battle: number) {
    const seed = [purpose, battle].map(n => n.toString(16).padStart(8, '0')).join('');
    this.#prng = new showdown.PRNG(`gen5,${seed}`);

    // The first numbers from similar seeds are similar.
    for (let i = 0; i < 8; i += 1) {
      this.#prng.random();
    }
  }

  /** A number from 0 up to, but not including, `n`. */
  below(n: number): number {
    return this.#prng.random(n);
  }

  /** Whether something with this percentage chance happens. */
  chance(percent: number): boolean {
    return this.below(100) < percent;
  }

  /** One of `items`. */
  from<T>(items: readonly T[]): T {
    if (items.length === 0) {
      throw new Error('nothing to pick from');
    }

    return items[this.below(items.length)] as T;
  }

  /** A copy of `items` in a random order. */
  shuffled<T>(items: readonly T[]): T[] {
    const copy = [...items];
    this.#prng.shuffle(copy);
    return copy;
  }
}
