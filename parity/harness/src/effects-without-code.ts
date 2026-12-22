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
//
// For the engine's list of effects that have code (effect-list.ts), `handledElsewhere` tells
// them apart without playing a battle, since no battle can reach some of them. One counts as
// handled if the text of any of Showdown's functions names it in quotes, or its data has a
// fixed value for an event. That errs towards listing one: an effect named for some other
// reason is listed too, which only makes the engine refuse it until it's ported.

import { wrap } from './calculation.ts';
import type { Callback } from './effects.ts';
import type { Battle, Dex, Pokemon, Showdown } from './showdown.ts';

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

/**
 * The effects among `withoutCode` that Showdown handles somewhere other than in functions of
 * their own: those that one of `functions` names, such as Levitate in `Pokemon.isGrounded`,
 * and those with a fixed value for an event, such as Battle Armor's `onCriticalHit: false`.
 * The rest, such as Honey Gather, do nothing in battle.
 *
 * @param functions - every function of Showdown's that a battle can run: the effects' and the
 * battle engine's
 */
export function handledElsewhere(
  withoutCode: Iterable<string>,
  functions: Pick<Callback, 'run'>[],
  { data }: Pick<Dex, 'data'>,
): string[] {
  const texts = functions.map(({ run }) => Function.prototype.toString.call(run));
  const tables = { ability: data.Abilities, item: data.Items };

  return [...withoutCode].filter(effect => {
    const [kind, id] = effect.split(':') as ['ability' | 'item', string];
    const entry = tables[kind][id] ?? {};
    const fixed = Object.entries(entry).some(
      ([key, value]) => /^on[A-Z]/.test(key) && typeof value !== 'function',
    );
    return fixed || texts.some(text => text.includes(`"${id}"`) || text.includes(`'${id}'`));
  });
}
