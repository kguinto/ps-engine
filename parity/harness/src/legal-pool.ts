// Says what's legal in a regulation, by asking Showdown's own team validator.
//
// A pool has every species and item that's legal in one format of one build, found by trying
// each in an otherwise plain set, and can check a set or a whole team. Nothing here knows the
// rules: a team is legal when the validator finds no problem with it, so a full team of six,
// Species Clause, Item Clause, Stat Points and learnsets are all Showdown's to judge.
//
// A set with no Stat Points and the Serious nature is refused, because Showdown takes it for one
// nobody finished. The validator says how to say it's meant: any other neutral nature, which
// changes nothing in battle. So the plain sets here are Hardy.
//
// random.ts builds random teams from a pool, and make-legal.ts legal ones for scenarios.

import type { GameType, PokemonSet } from './scenario.ts';
import type { Showdown, Validator } from './showdown.ts';
import { formatOf } from './showdown.ts';

/** A name as Showdown's id for it: lower case, letters and digits only. */
export const toId = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, '');

/** A neutral nature that Showdown accepts in a set with no Stat Points. */
export const PLAIN_NATURE = 'hardy';

/** No Stat Points in any stat. */
export const NO_POINTS = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 } as const;

/** A set as Showdown's validator wants it. */
export const forValidator = (set: PokemonSet) => ({
  name: set.nickname ?? set.species,
  species: set.species,
  gender: set.gender,
  shiny: set.shiny,
  ability: set.ability,
  item: set.item ?? '',
  nature: set.nature,
  level: 50,
  evs: { ...set.stat_points },
  moves: [...set.moves],
});

/** Everything that's legal in a regulation, according to Showdown. */
export class LegalPool {
  readonly validator: Validator;

  readonly species: string[];

  readonly items: string[];

  readonly natures: string[];

  constructor(showdown: Showdown, regulation: string, gameType?: GameType) {
    this.validator = showdown.TeamValidator.get(formatOf(showdown, regulation, gameType).id);
    const { dex } = this.validator;
    this.natures = dex.natures.all().map(n => n.id);

    const bare = (species: string, item: string | null): PokemonSet | null => {
      const { abilities, gender } = dex.species.get(species);
      const move = [...dex.species.getMovePool(species)][0];

      if (!move) {
        return null;
      }

      return {
        nickname: null,
        species,
        gender: (gender || 'M') as PokemonSet['gender'],
        shiny: false,
        ability: toId(abilities['0'] as string),
        item,
        nature: PLAIN_NATURE,
        stat_points: { ...NO_POINTS },
        moves: [move],
      };
    };

    const legal = (set: PokemonSet | null) => set !== null && this.problems(set) === null;
    this.species = dex.species
      .all()
      .filter(s => !s.isNonstandard && !s.battleOnly && legal(bare(s.id, null)))
      .map(s => s.id);
    const holder = this.species[0] as string;
    this.items = dex.items
      .all()
      .filter(i => !i.isNonstandard && legal(bare(holder, i.id)))
      .map(i => i.id);

    if (this.species.length < 100 || this.items.length < 50) {
      throw new Error(
        `only ${this.species.length} species and ${this.items.length} items are legal`,
      );
    }
  }

  /** What's wrong with a set by itself, or null. */
  problems(set: PokemonSet): string[] | null {
    return this.validator.validateSet(forValidator(set), {});
  }

  /** What's wrong with a whole team, or null. */
  teamProblems(team: PokemonSet[]): string[] | null {
    return this.validator.validateTeam(team.map(forValidator));
  }
}
