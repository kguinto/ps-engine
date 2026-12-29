// Makes sets that do as little as Champions' rules allow, for the Pokémon in a scenario that
// aren't what it's about.
//
// Scenarios used to give these Honey Gather and Nasty Plot, which most Pokémon can't have. The
// legal stand-ins for them are ranked here:
// - **A move that only raises its user's own stats**, those that attack before those that
//   defend, since a Pokémon that only fills a place never attacks. None changes Speed, evasion
//   or an ally, or leaves a volatile condition behind.
// - **An ability with as few functions as possible**, counting functions that act on others, on
//   entering or every turn as worse. An ability with no function can still act, as Levitate
//   does, so a few are ranked by hand.
//
// A ranking is only a first guess: make-legal.ts plays each battle, and passes over a set that
// makes itself heard.

import { NO_POINTS, PLAIN_NATURE, toId } from './legal-sets.ts';
import type { LegalPool } from './legal-sets.ts';
import type { Picker } from './picker.ts';
import type { PokemonSet, Stats } from './scenario.ts';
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

/** Natures that change Speed, and one that changes nothing. */
const NATURES = [PLAIN_NATURE, 'sassy', 'timid'];

/** A Pokémon's Speed as Showdown works it out for Champions, at level 50. */
export function speedOf(dex: Dex, set: PokemonSet): number {
  const stat = dex.species.get(set.species).baseStats.spe + set.stat_points.spe + 20;
  const nature = dex.natures.get(set.nature);

  if (nature.plus === 'spe') {
    return Math.floor((stat * 110) / 100);
  }

  return nature.minus === 'spe' ? Math.floor((stat * 90) / 100) : stat;
}

/**
 * The nature and Speed points that give a species this Speed, keeping `others` in the other
 * stats, or null if none do.
 */
export function pointsForSpeed(
  dex: Dex,
  set: PokemonSet,
  speed: number,
): { nature: string; stat_points: Stats } | null {
  const others = Object.entries(set.stat_points)
    .filter(([stat]) => stat !== 'spe')
    .reduce((sum, [, points]) => sum + (points as number), 0);

  for (const nature of NATURES) {
    for (let spe = 0; spe <= Math.min(32, 66 - others); spe += 1) {
      const stat_points = { ...set.stat_points, spe };

      if (speedOf(dex, { ...set, nature, stat_points }) === speed) {
        return { nature, stat_points };
      }
    }
  }

  return null;
}

/** Species with an ability quiet enough to sit on any bench. */
const quietSpecies = new WeakMap<LegalPool, string[]>();

/**
 * A Pokémon for a place the scenario doesn't use, picked at random from the quiet ones.
 *
 * @param taken - the dex numbers its team already has
 */
export function benchMember(pick: Picker, pool: LegalPool, taken: Set<number>): PokemonSet {
  const { dex } = pool.validator;
  const quiet =
    quietSpecies.get(pool) ??
    pool.species.filter(
      id => noise(dex, quietAbilities(dex, id)[0] ?? '') < 3 && fillerMoves(dex, id).length > 0,
    );
  quietSpecies.set(pool, quiet);

  for (const id of pick.shuffled(quiet)) {
    const species = dex.species.get(id);
    const set: PokemonSet = {
      nickname: null,
      species: id,
      gender: (species.gender || 'M') as PokemonSet['gender'],
      shiny: false,
      ability: quietAbilities(dex, id)[0] as string,
      item: null,
      nature: PLAIN_NATURE,
      stat_points: { ...NO_POINTS },
      moves: fillerMoves(dex, id).slice(0, 1),
    };

    if (!taken.has(species.num) && pool.problems(set) === null) {
      return set;
    }
  }

  throw new Error('no quiet Pokémon is left for the bench');
}
