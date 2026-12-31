// Lists what each Pokémon in a scenario could become so that its team is legal, nearest to what
// it was first. legal-search.ts tries them.
//
// A set can keep its species, with a legal ability in place of one it can't have and a filler
// move in place of one it can't learn. Or another species can stand in for it: one that has
// everything the scenario needs of it, and is as close as possible in what hits it, how well,
// and its stats, with the same Speed if Stat Points and a nature can give it. The Speed
// matters most: with the same Speed, the same moves come in the same order and the same ties
// draw the same numbers.
//
// What the scenario needs is every move that isn't only a filler, and the ability if the scenario
// names it. A move or ability that the scenario names is always needed, but for Honey Gather:
// nobody can have it, and a scenario names it only as the ability that a move such as Skill Swap
// or Worry Seed replaced, as in `|-ability|p2a: Snorlax|Insomnia|Honey Gather|[from] move: Worry
// Seed`. rewritten-text.ts writes the new ability into that line instead.
//
// Many scenarios gave a Pokémon more Stat Points than the 66 a set may have, such as 32 each in
// HP, Defense and Special Defense to make it last. Both kinds of variant keep its Speed and take
// what's over from the other stats, a point at a time from whichever has most, HP first where
// they tie, rather than the same share of each. Which stat a hit uses depends on the hit, so this
// keeps the stat that moves most as close as it can be, whichever that is; HP goes first since no
// damage is worked out from it. The battle still has to go the same way, and the report notes the
// lowered points.
//
// Ditto learns no filler, only Transform, so a species with none fills the turn with a move of
// its own.

import { NO_POINTS, PLAIN_NATURE, toId } from './legal-pool.ts';
import type { LegalPool } from './legal-pool.ts';
import type { NamedThings } from './named-things.ts';
import { FILLER_MOVES, fillerMoves, quietAbilities } from './fillers.ts';
import type { PokemonSet, Stats } from './scenario.ts';
import type { Dex } from './showdown.ts';

/** The most species tried in place of one. */
const MOST_STAND_INS = 24;

/** Natures that change Speed, and one that changes nothing. */
const NATURES = [PLAIN_NATURE, 'sassy', 'timid'];

/** The most Stat Points a set can have in all. */
export const MOST_POINTS = 66;

/** The most Stat Points a set can have in one stat. */
const MOST_IN_ONE = 32;

/** The stats other than Speed, in the order they lose a point when they have as many. */
const LOWERED_FIRST: (keyof Stats)[] = ['hp', 'atk', 'def', 'spa', 'spd'];

/** All the Stat Points but Speed's. */
export const othersThanSpeed = (points: Stats) =>
  LOWERED_FIRST.reduce((sum, stat) => sum + points[stat], 0);

/**
 * The Stat Points with Speed's kept, and the rest lowered until they add up to no more than
 * `most`: a point at a time from whichever has most, HP first where they tie.
 */
export function withinPoints(points: Stats, most: number): Stats {
  const lowered = { ...points };

  for (let over = othersThanSpeed(points) - most; over > 0; over -= 1) {
    const top = LOWERED_FIRST.reduce((a, b) => (lowered[b] > lowered[a] ? b : a));
    lowered[top] -= 1;
  }

  return lowered;
}

/** The set with its Stat Points lowered to the limit, as {@link withinPoints} does. */
const withinLimit = (set: PokemonSet): PokemonSet =>
  othersThanSpeed(set.stat_points) + set.stat_points.spe > MOST_POINTS
    ? { ...set, stat_points: withinPoints(set.stat_points, MOST_POINTS - set.stat_points.spe) }
    : set;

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
 * The nature and Speed points that give a species this Speed, keeping the set's points in the
 * other stats if there's room, or else lowering them as {@link withinPoints} does, or null if
 * none do.
 */
export function pointsForSpeed(
  dex: Dex,
  set: PokemonSet,
  speed: number,
): { nature: string; stat_points: Stats } | null {
  const room = MOST_POINTS - othersThanSpeed(set.stat_points);

  for (const lowering of [false, true]) {
    for (const nature of NATURES) {
      for (let spe = 0; spe <= (lowering ? MOST_IN_ONE : Math.min(MOST_IN_ONE, room)); spe += 1) {
        const stat_points = withinPoints({ ...set.stat_points, spe }, MOST_POINTS - spe);

        if (speedOf(dex, { ...set, nature, stat_points }) === speed) {
          return { nature, stat_points };
        }
      }
    }
  }

  return null;
}

/** What a set could become. */
export interface Variants {
  /** Sets of the same species, nearest first. Just the set itself if it's legal. */
  kept: PokemonSet[];
  /** Sets of other species, nearest first. */
  standIns: PokemonSet[];
  /** The sets of each of those species with every filler and unneeded ability they could have,
   * for when the first few change something the battle uses. Listed only when asked, since there
   * are many. */
  every: () => PokemonSet[];
  /** What the scenario needs of it, in words, for when nothing legal has it all. */
  needs: string;
}

/** Whether a move is only there to fill a turn. */
const isFiller = (dex: Dex, named: NamedThings, move: string) =>
  FILLER_MOVES.includes(move) && !named.has(move, dex.moves.get(move).name);

/** The set with its nature changed if Showdown would take its lack of Stat Points for a mistake. */
export function withPlainNature(set: PokemonSet): PokemonSet {
  const empty = Object.values(set.stat_points).every(points => points === 0);
  return empty && set.nature === 'serious' ? { ...set, nature: PLAIN_NATURE } : set;
}

/** How differently two species take hits, and how far apart their stats are. */
function distance(dex: Dex, from: string, to: string): number {
  const [a, b] = [dex.species.get(from), dex.species.get(to)];
  const taken = (attack: string, types: string[]) =>
    dex.getImmunity(attack, types) ? dex.getEffectiveness(attack, types) : -4;
  const hits = dex.types
    .names()
    .filter(type => type !== 'Stellar')
    .reduce((sum, type) => sum + Math.abs(taken(type, a.types) - taken(type, b.types)), 0);
  const stats = (Object.keys(NO_POINTS) as (keyof Stats)[])
    .filter(stat => stat !== 'spe')
    .reduce((sum, stat) => sum + Math.abs(a.baseStats[stat] - b.baseStats[stat]), 0);
  return hits + stats / 25;
}

/** Lists what each of a scenario's sets could become. */
export class LegalVariants {
  readonly #pool: LegalPool;

  readonly #named: NamedThings;

  constructor(pool: LegalPool, named: NamedThings) {
    this.#pool = pool;
    this.#named = named;
  }

  get #dex() {
    return this.#pool.validator.dex;
  }

  /** What a set could become. */
  of(original: PokemonSet): Variants {
    const set = withPlainNature(withinLimit(original));
    const dex = this.#dex;
    const { name } = dex.species.get(set.species);
    const pinned =
      this.#named.species(name, 'file') || Boolean(dex.items.get(set.item ?? '').megaStone);
    const needed = set.moves.filter(move => !isFiller(dex, this.#named, move));
    const ability = this.#neededAbility(set);
    const words = [
      ...(ability === null ? [] : [dex.abilities.get(ability).name]),
      ...needed.map(move => dex.moves.get(move).name),
    ];
    const isLegal = this.#pool.problems(set) === null;
    const variants = (most?: number) => ({
      kept: isLegal ? [set] : this.#kept(set, most),
      standIns: pinned ? [] : this.#standIns(set, needed, ability, most),
    });
    return {
      ...variants(),
      every: () => {
        const { kept, standIns } = variants(Infinity);
        return [...kept, ...standIns];
      },
      needs: `${name}${pinned ? ' (named)' : ''} with ${words.join(', ') || 'nothing needed'}`,
    };
  }

  /** The ability a stand-in has to have, or null for any. */
  #neededAbility({ ability }: PokemonSet): string | null {
    const named = this.#named.has(ability, this.#dex.abilities.get(ability).name);
    return named && ability !== 'honeygather' ? ability : null;
  }

  /** The same species with only what it can't have replaced. */
  #kept(set: PokemonSet, most?: number): PokemonSet[] {
    const dex = this.#dex;

    if (!this.#pool.species.includes(set.species)) {
      return [];
    }

    const own = quietAbilities(dex, set.species);
    const needed = this.#neededAbility(set);
    const abilities = own.includes(set.ability) ? [set.ability] : own.filter(() => needed === null);
    return abilities.flatMap(ability => this.#withFillers({ ...set, ability }, most));
  }

  /** The set with each filler it can't learn replaced, one variant for each filler it can. */
  #withFillers(set: PokemonSet, most = 3): PokemonSet[] {
    const dex = this.#dex;
    const known = dex.species.getMovePool(set.species);
    const isGap = (move: string) => !known.has(move) && isFiller(dex, this.#named, move);
    const fillers = fillerMoves(dex, set.species);
    const spare = (fillers.length > 0 ? fillers : [...known]).filter(m => !set.moves.includes(m));
    const gaps = set.moves.filter(isGap).length;
    const choices = gaps === 0 ? 1 : Math.min(most, spare.length - gaps + 1);

    return Array.from({ length: Math.max(choices, 0) }, (_, first) => {
      const next = spare.slice(first)[Symbol.iterator]();
      return { ...set, moves: set.moves.map(m => (isGap(m) ? (next.next().value as string) : m)) };
    }).filter(variant => this.#pool.problems(variant) === null);
  }

  /** Other species that have everything needed, nearest first, each with its quietest ability and
   * first filler, or all of them if there can be more than one. */
  #standIns(set: PokemonSet, needed: string[], ability: string | null, most = 1): PokemonSet[] {
    const dex = this.#dex;
    const { num } = dex.species.get(set.species);
    const speed = speedOf(dex, set);
    const found: { sets: PokemonSet[]; id: string; distance: number }[] = [];

    for (const id of this.#pool.species) {
      const species = dex.species.get(id);
      const known = dex.species.getMovePool(id);
      const own = quietAbilities(dex, id);

      if (
        species.num !== num &&
        needed.every(move => known.has(move)) &&
        (ability === null || own.includes(ability))
      ) {
        const plain = { ...set, species: id };
        const tuned = pointsForSpeed(dex, plain, speed);
        const gender = species.gender || (set.gender === 'N' ? 'M' : set.gender);
        const quietest = own.includes(set.ability) ? set.ability : (own[0] as string);
        // The quietest comes first.
        const abilities = most > 1 ? [...new Set([quietest, ...own])] : [quietest];
        const variants = (ability === null ? abilities : [ability]).flatMap(having =>
          this.#withFillers(
            { ...plain, ...tuned, gender: gender as PokemonSet['gender'], ability: having },
            most,
          ),
        );

        if (variants.length > 0) {
          found.push({
            sets: variants,
            id,
            distance: distance(dex, set.species, id) + (tuned ? 0 : 20),
          });
        }
      }
    }

    return found
      .toSorted((a, b) => a.distance - b.distance || a.id.localeCompare(b.id))
      .slice(0, MOST_STAND_INS)
      .flatMap(({ sets }) => sets);
  }
}

/** Whether two sets are the same Pokémon to Species Clause. */
export const sameSpecies = (dex: Dex, a: PokemonSet, b: PokemonSet) =>
  dex.species.get(toId(a.species)).num === dex.species.get(toId(b.species)).num;
