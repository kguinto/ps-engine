// Lists the effects whose use is measured, with the code each one has in Showdown.
//
// An effect here is a move, ability, item or condition with at least one function, such
// as `onResidual`. Moves, abilities and items are those in ps-data, which are all a legal
// team can bring in some patch; conditions are all of Showdown's, including those that belong
// to a move that isn't in ps-data. The functions come from
// Showdown's data as Champions sees it, so one that Champions replaces isn't listed.
//
// ps-data can't give the list by itself: it leaves out plain functions, so an effect such
// as Cheri Berry looks as if it has no code. Effects that only Showdown's battle engine
// handles, such as Levitate, have no function of their own: effects-without-code.ts has them.

import { readdirSync } from 'node:fs';
import { join } from 'node:path';

import type { DataTable, Showdown } from './showdown.ts';

/** A function Showdown runs for an effect. */
export interface Callback {
  /** The effect, such as `ability:drizzle`. */
  effect: string;
  /** Where the function is in the effect's data, such as `condition.onStart`. */
  name: string;
  run: object;
}

/** Every function in an effect's data, including those in objects inside it. */
function callbacksIn(effect: string, data: object, path = ''): Callback[] {
  return Object.entries(data).flatMap(([key, value]: [string, unknown]) => {
    const name = path + key;

    if (typeof value === 'function') {
      return [{ effect, name, run: value }];
    }

    return value && typeof value === 'object' ? callbacksIn(effect, value, `${name}.`) : [];
  });
}

/** What ps-data has of one kind, by id. */
const idsIn = (gameData: string, folder: string) =>
  readdirSync(join(gameData, folder))
    .filter(file => file.endsWith('.json'))
    .map(file => file.slice(0, -'.json'.length))
    .toSorted();

/** The abilities and items in ps-data, such as `ability:levitate`.
 *
 * @param gameData - ps-data's `data` folder
 */
export function abilitiesAndItems(gameData: string): string[] {
  return [
    ...idsIn(gameData, 'abilities').map(id => `ability:${id}`),
    ...idsIn(gameData, 'items').map(id => `item:${id}`),
  ];
}

/**
 * Every callback of every effect.
 *
 * @param gameData - ps-data's `data` folder
 */
export function effectCallbacks(showdown: Showdown, gameData: string): Callback[] {
  const { data } = showdown.Dex.mod('champions');
  const listed = (folder: string) => idsIn(gameData, folder);
  const kinds: [string, DataTable, string[]][] = [
    ['ability', data.Abilities, listed('abilities')],
    ['item', data.Items, listed('items')],
    ['move', data.Moves, listed('moves')],
    ['condition', data.Conditions, Object.keys(data.Conditions)],
  ];

  const moves = new Set(listed('moves'));
  // Something else can start the condition of a move that isn't in ps-data, as Psychic Noise
  // does with Heal Block's. The rest of such a move can't run.
  const conditions = Object.entries(data.Moves)
    .filter(([id]) => !moves.has(id))
    .flatMap(([id, move]) => callbacksIn(`move:${id}`, move))
    .filter(({ name }) => name.startsWith('condition.'));

  const callbacks = kinds.flatMap(([kind, table, ids]) =>
    ids.toSorted().flatMap(id => {
      const entry = table[id];

      if (!entry) {
        throw new Error(`ps-data has the ${kind} ${id}, but this version of Showdown doesn't`);
      }

      return callbacksIn(`${kind}:${id}`, entry);
    }),
  );
  return [...callbacks, ...conditions];
}
