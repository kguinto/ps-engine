// Makes up battles for checking the harness: legal teams, and choices picked at
// random.
//
// Teams are six different species with different items, built from everything
// Showdown's validator allows in the regulation, and checked by it again as a
// whole. A quarter of battles are mirror matches, which are full of speed ties.
//
// Choices are random but legal: team order, moves and targets, sometimes switching
// or Mega Evolving. Showdown rejects some choices only once they're tried; then
// the battle is played again up to that point and another choice is picked.
//
// Everything comes from the battle's number, so the same number always gives the
// same battle, and a battle that goes wrong can be made again.

import { Picker } from './picker.ts';
import { Session } from './recorder.ts';
import { RefusedChoice } from './refused-choice.ts';
import type { Choices, PokemonSet, Scenario, Stats } from './scenario.ts';
import type { ActiveRequest, Request, Showdown, Validator } from './showdown.ts';
import { formatOf } from './showdown.ts';

/** Long enough for nearly every battle to finish. */
const MAX_STEPS = 150;

/** A name as Showdown's id for it: lower case, letters and digits only. */
const toId = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, '');

/** A set as Showdown's validator wants it. */
const forValidator = (set: PokemonSet) => ({
  name: set.species,
  species: set.species,
  gender: set.gender,
  ability: set.ability,
  item: set.item ?? '',
  nature: set.nature,
  level: 50,
  // Showdown takes a set with no Stat Points at all for a mistake.
  evs: Object.values(set.stat_points).some(n => n > 0)
    ? { ...set.stat_points }
    : { ...set.stat_points, hp: 1 },
  moves: [...set.moves],
});

/** Everything that's legal in a regulation, according to Showdown. */
class Pool {
  readonly validator: Validator;

  readonly species: string[];

  readonly items: string[];

  readonly natures: string[];

  constructor(showdown: Showdown, regulation: string) {
    this.validator = showdown.TeamValidator.get(formatOf(showdown, regulation).id);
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
        nature: 'serious',
        stat_points: spread([], 0),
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

  problems(set: PokemonSet): string[] | null {
    return this.validator.validateSet(forValidator(set), {});
  }
}

/** Puts up to 32 Stat Points in each stat, in order, until they run out. */
function spread(order: (keyof Stats)[], total: number): Stats {
  const stats: Stats = { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 };
  let left = total;

  for (const stat of order) {
    stats[stat] = Math.min(32, left);
    left -= stats[stat];
  }

  return stats;
}

/** What a team already has, which a new member can't repeat. */
interface Taken {
  /** Dex numbers, so that two formes of one species count as the same. */
  species: Set<number>;
  items: Set<string>;
}

/**
 * A random set for a team, or null if it can't join: its species or item is
 * already taken, or the validator rejects it.
 *
 * @remarks
 * The picks are made in the same order whatever happens, so the same battle number
 * always gives the same team.
 */
function randomSet(
  pick: Picker,
  pool: Pool,
  taken: Taken,
  stones: Map<string, string[]>,
  plain: string[],
): PokemonSet | null {
  const { dex, ruleTable } = pool.validator;
  const species = dex.species.get(pick.from(pool.species));

  if (taken.species.has(species.num)) {
    return null;
  }

  const own = stones.get(species.id);
  const item = own && pick.chance(50) ? pick.from(own) : pick.from(plain);

  if (taken.items.has(item)) {
    return null;
  }

  const set: PokemonSet = {
    nickname: null,
    species: species.id,
    gender: (species.gender || pick.from(['M', 'F'])) as PokemonSet['gender'],
    shiny: pick.chance(10),
    ability: toId(pick.from(Object.values(species.abilities))),
    item,
    nature: pick.from(pool.natures),
    stat_points: spread(
      pick.shuffled(['hp', 'atk', 'def', 'spa', 'spd', 'spe'] as const),
      ruleTable.evLimit ?? 66,
    ),
    moves: pick.shuffled([...dex.species.getMovePool(species.id)]).slice(0, 4),
  };
  return pool.problems(set) ? null : set;
}

function randomTeam(pick: Picker, pool: Pool): PokemonSet[] {
  const { dex } = pool.validator;
  const stones = new Map<string, string[]>();

  for (const id of pool.items) {
    for (const base of Object.keys(dex.items.get(id).megaStone ?? {})) {
      stones.set(toId(base), [...(stones.get(toId(base)) ?? []), id]);
    }
  }

  const plain = pool.items.filter(id => !dex.items.get(id).megaStone);
  const team: PokemonSet[] = [];
  const taken: Taken = { species: new Set(), items: new Set() };

  for (let tries = 0; team.length < 6; tries += 1) {
    if (tries > 1000) {
      throw new Error("couldn't make a legal team");
    }

    const set = randomSet(pick, pool, taken, stones, plain);

    if (set) {
      team.push(set);
      taken.species.add(dex.species.get(set.species).num);
      taken.items.add(set.item ?? '');
    }
  }

  const problems = pool.validator.validateTeam(team.map(forValidator));

  if (problems) {
    throw new Error(`made an illegal team: ${problems.join('; ')}`);
  }

  return team;
}

/** Moves that need a target chosen, and the targets they can have. */
function targets(kind: string | undefined, slot: number): string[] {
  const ally = `-${2 - slot}`;

  if (kind === 'normal' || kind === 'any') {
    return ['1', '2', '1', '2', '1', '2', ally];
  }

  if (kind === 'adjacentFoe') {
    return ['1', '2'];
  }

  if (kind === 'adjacentAlly') {
    return [ally];
  }

  if (kind === 'adjacentAllyOrSelf') {
    return ['-1', '-2'];
  }

  return [];
}

/** One side's choice. It may be refused, since some things only come out by trying. */
function randomChoice(pick: Picker, request: Request): string {
  const { pokemon } = request.side;

  if (request.teamPreview) {
    const order = pick.shuffled(pokemon.map((_, i) => i + 1));
    return `team ${order.slice(0, request.maxChosenTeamSize ?? order.length).join('')}`;
  }

  const fainted = (i: number) => pokemon[i]?.condition.endsWith(' fnt') ?? true;
  const bench = pick.shuffled(pokemon.map((_, i) => i).filter(i => !pokemon[i]?.active));
  const healthy = bench.filter(i => !fainted(i));
  const next = () => healthy.pop();

  if (request.forceSwitch) {
    const choices = request.forceSwitch.map((must, slot) => {
      if (!must) {
        return 'pass';
      }

      const i = pokemon[slot]?.reviving ? bench.find(fainted) : next();
      return i === undefined ? 'pass' : `switch ${i + 1}`;
    });
    return choices.join(', ');
  }

  let mega = false;

  const act = (active: ActiveRequest, slot: number) => {
    if (fainted(slot) || pokemon[slot]?.commanding) {
      return 'pass';
    }

    if (!active.trapped && !active.maybeTrapped && pick.chance(12)) {
      const i = next();

      if (i !== undefined) {
        return `switch ${i + 1}`;
      }
    }

    const usable = active.moves.map((_, i) => i).filter(i => !active.moves[i]?.disabled);
    const i = usable.length > 0 ? pick.from(usable) : 0;
    const aims = targets(active.moves[i]?.target, slot);
    // A locked move takes no target.
    const aim = aims.length > 0 && active.moves.length > 1 ? ` ${pick.from(aims)}` : '';
    const evolve = active.canMegaEvo && !mega && pick.chance(60);

    if (evolve) {
      mega = true;
    }

    return `move ${i + 1}${aim}${evolve ? ' mega' : ''}`;
  };

  return (request.active ?? []).map(act).join(', ');
}

const pools = new Map<string, Pool>();

/** Makes up a battle and plays it to find out what can be chosen. The same number
 * always gives the same battle. */
export function randomScenario(showdown: Showdown, regulation: string, number: number): Scenario {
  const pool = pools.get(regulation) ?? new Pool(showdown, regulation);
  pools.set(regulation, pool);
  const pick = new Picker(showdown, 1, number);
  const team = randomTeam(pick, pool);
  // Mirror matches are full of speed ties.
  const other = pick.chance(25) ? structuredClone(team) : randomTeam(pick, pool);
  const scenario: Scenario = {
    about: `random battle ${number}`,
    expect: [],
    regulation,
    patch: null,
    seed: `sodium,${number.toString(16).padStart(32, '0')}`,
    players: [
      { name: 'Red', team },
      { name: 'Blue', team: other },
    ],
    choices: [],
  };

  let session = new Session(showdown, scenario);

  while (!session.battle.ended && scenario.choices.length < MAX_STEPS) {
    for (let tries = 0; ; tries += 1) {
      const choices: Choices = {};

      for (const side of ['p1', 'p2'] as const) {
        const request = session.request(side);

        if (request && !request.wait) {
          choices[side] = tries < 20 ? randomChoice(pick, request) : 'default';
        }
      }

      try {
        session.choose(choices);
        scenario.choices.push(choices);
        break;
      } catch (error) {
        if (!(error instanceof RefusedChoice) || tries > 20) {
          throw error;
        }

        // Being refused changed Showdown's state, so go back to before it.
        session = new Session(showdown, scenario);

        for (const earlier of scenario.choices) {
          session.choose(earlier);
        }
      }
    }
  }

  return scenario;
}
