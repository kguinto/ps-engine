// Abilities and items that do something in battle but have no function of their own, and
// which battles they matter in.
//
// Showdown handles them elsewhere: Levitate in its battle engine, Light Clay in the code of
// Reflect and moves like it, and Battle Armor by a fixed value, `onCriticalHit: false`.
// Coverage finds an effect by its functions (effects.ts), so it can't see these.
//
// Instead, one counts as used in a battle when Showdown asks whether a Pokémon has it, by
// name, and the answer is yes, or when Showdown finds its fixed value for an event. Which
// of the code that follows ran is counted where that code is, not here.
//
// One that does nothing in battle, such as Honey Gather, is listed too, and never counts as
// used.

import { wrap } from './calculation.ts';
import type { Callback } from './effects.ts';
import type { Battle, Pokemon, Showdown } from './showdown.ts';

/** The abilities and items among `listed` that aren't in `callbacks`, such as `ability:levitate`. */
export function effectsWithoutCode(listed: string[], callbacks: Callback[]): Set<string> {
  const withCode = new Set(callbacks.map(({ effect }) => effect));
  return new Set(listed.filter(effect => !withCode.has(effect)));
}

/**
 * Calls `used` whenever one of these effects matters in a battle. It wraps methods of that
 * battle only.
 */
export function watchUses(
  battle: Battle,
  { toID }: Pick<Showdown, 'toID'>,
  effects: Set<string>,
  used: (effect: string) => void,
) {
  const use = (effect: string) => {
    if (effects.has(effect)) {
      used(effect);
    }
  };

  const watchQuestion = (pokemon: Pokemon, method: string, kind: 'ability' | 'item') => {
    wrap(pokemon, method, (ask, args) => {
      const answer = ask(...args);

      // It can be asked about several at once, or about having any item at all.
      if (answer && [args[0]].flat().some(name => toID(name) === pokemon[kind])) {
        use(`${kind}:${pokemon[kind]}`);
      }

      return answer;
    });
  };

  for (const pokemon of battle.sides.flatMap(side => side.pokemon)) {
    watchQuestion(pokemon, 'hasAbility', 'ability');
    watchQuestion(pokemon, 'hasItem', 'item');
  }

  wrap(battle, 'findEventHandlers', (find, args) => {
    const handlers = find(...args) as {
      callback?: unknown;
      effect: { id: string; effectType: string };
    }[];

    for (const { callback, effect } of handlers) {
      if (callback !== undefined && typeof callback !== 'function') {
        use(`${effect.effectType.toLowerCase()}:${effect.id}`);
      }
    }

    return handlers;
  });
}
