// What fills a place without doing much: the moves and abilities that do as little as Champions'
// rules allow, and whole Pokémon made of them for the bench. They're for the Pokémon in a scenario
// that aren't what it's about.
//
// Scenarios used to give these Honey Gather and Nasty Plot, which most Pokémon can't have. The
// legal stand-ins for them are ranked here:
// - **A move that only raises its user's own stats**, those that attack before those that
//   defend, since a Pokémon that only fills a place never attacks. None changes Speed, evasion
//   or an ally, or leaves a volatile condition behind. The last resorts, for a Pokémon that can
//   learn none of those, may change Speed or priority, as Agility and Endure do, and so may an
//   ability such as Prankster: battle-uses.ts watches what decides who moves first for that.
// - **An ability with as few functions as possible**, counting functions that act on others, on
//   entering or every turn as worse. An ability with no function can still act, as Levitate
//   does, so a few are ranked by hand.
//
// A ranking is only a first guess: team-trial.ts plays each battle, and legal-search.ts passes over a set that
// makes itself heard.

import { NO_POINTS, PLAIN_NATURE, toId } from './legal-pool.ts';
import type { LegalPool } from './legal-pool.ts';
import type { NamedThings } from './named-things.ts';
import type { Picker } from './picker.ts';
import type { PokemonSet } from './scenario.ts';
import type { Dex } from './showdown.ts';

/** Moves that only raise their user's own stats, quietest first. */
export const FILLER_MOVES = [
  'nastyplot',
  'swordsdance',
  'calmmind',
  'bulkup',
  'irondefense',
  'acidarmor',
  'cottonguard',
  'amnesia',
  'growth',
  'workup',
];

/**
 * What a Pokémon that can learn none of those uses instead: other moves for its user alone. The
 * last few do nothing, or fail, for one that's awake, unhurt and not attacked.
 */
const LAST_RESORTS = [
  'honeclaws',
  'coil',
  'cosmicpower',
  'recover',
  'roost',
  'softboiled',
  'synthesis',
  'moonlight',
  'agility',
  'dragondance',
  'doubleteam',
  'rest',
  'sleeptalk',
  'endure',
];

/** Abilities whose effect is in the battle engine's own code, so they have no function. */
const HANDLED_BY_THE_ENGINE = new Set(['levitate', 'stall', 'shellarmor', 'battlearmor']);

/** Events where an ability acts by itself, or on others, rather than only on what's done to it. */
const LOUD = /^on(?:Any|Ally|Foe|Start|SwitchIn|PreStart|Residual|Update|Weather|Terrain|Faint)/;

/** How likely an ability is to do something in a battle that isn't about it. */
export function noise(dex: Dex, ability: string): number {
  const functions = Object.entries(dex.abilities.get(ability))
    .filter(([, value]) => typeof value === 'function')
    .map(([name]) => name);
  const loud = functions.filter(name => LOUD.test(name)).length;
  return functions.length + 5 * loud + (HANDLED_BY_THE_ENGINE.has(ability) ? 3 : 0);
}

/** A species' abilities, quietest first. */
export const quietAbilities = (dex: Dex, species: string): string[] =>
  [...new Set(Object.values(dex.species.get(species).abilities).map(toId))].toSorted(
    (a, b) => noise(dex, a) - noise(dex, b) || a.localeCompare(b),
  );

/** The moves a species can learn that can fill a turn, quietest first. */
export function fillerMoves(dex: Dex, species: string): string[] {
  const known = dex.species.getMovePool(species);
  return [...FILLER_MOVES, ...LAST_RESORTS].filter(move => known.has(move));
}

/** Species with an ability quiet enough to sit on any bench. */
const quietSpecies = new WeakMap<LegalPool, string[]>();

/**
 * A Pokémon for a place the scenario doesn't use, picked at random from the quiet ones.
 *
 * @param taken - the dex numbers its team already has
 * @param named - what the scenario names. One without any of it is picked if there is one
 */
export function benchMember(
  pick: Picker,
  pool: LegalPool,
  taken: Set<number>,
  named?: Pick<NamedThings, 'has'>,
): PokemonSet {
  const { dex } = pool.validator;
  const quiet =
    quietSpecies.get(pool) ??
    pool.species.filter(
      id => noise(dex, quietAbilities(dex, id)[0] ?? '') < 3 && fillerMoves(dex, id).length > 0,
    );
  quietSpecies.set(pool, quiet);
  let fallback: PokemonSet | null = null;

  for (const id of pick.shuffled(quiet)) {
    const species = dex.species.get(id);
    const ability = quietAbilities(dex, id)[0] as string;
    const moves = fillerMoves(dex, id);
    const unnamed = moves.find(move => !named?.has(move, dex.moves.get(move).name));
    const set: PokemonSet = {
      nickname: null,
      species: id,
      gender: (species.gender || 'M') as PokemonSet['gender'],
      shiny: false,
      ability,
      item: null,
      nature: PLAIN_NATURE,
      stat_points: { ...NO_POINTS },
      moves: [unnamed ?? (moves[0] as string)],
    };

    if (!taken.has(species.num) && pool.problems(set) === null) {
      if (unnamed && !named?.has(ability, dex.abilities.get(ability).name)) {
        return set;
      }

      fallback ??= set;
    }
  }

  if (fallback) {
    return fallback;
  }

  throw new Error('no quiet Pokémon is left for the bench');
}
