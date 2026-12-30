// Looks for legal teams that play a scenario the same way.
//
// legal-variants.ts lists what each Pokémon could become. This tries them together: it starts
// with the nearest variant of each, changes one Pokémon at a time to whatever brings the battle
// closest to the scenario's, as team-trial.ts plays and compares it, and stops when the two are the
// same. Where a team has a species twice, one of them has to change, and either is tried. If the
// scenario's own seed doesn't work for any, the closest few are tried with other seeds.
//
// A filler or a new ability can still change something the battle uses, such as the Special
// Defense that a hit is measured against (battle-uses.ts). The search looks for teams without
// regard to that first. If what it finds has such a one, it tries every other that the Pokémon, or
// a species that could stand in for it, can have. Rewrites that change less come first, but those
// that change more are still given, since a scenario with an unsuitable filler and a note is
// better than none.
//
// It gives several rewrites if it finds them, nearest first, for kept-code.ts to choose from, since
// it can't see here whether a rewrite runs the same code. Or it says why there are none.

import { LegalVariants, sameSpecies } from './legal-variants.ts';
import type { Variants } from './legal-variants.ts';
import type { LegalPool } from './legal-pool.ts';
import { NamedThings } from './named-things.ts';
import type { PokemonSet, Recording, Scenario } from './scenario.ts';
import type { Dex, Showdown } from './showdown.ts';
import { TeamTrial, UNPLAYABLE } from './team-trial.ts';
import type { Original, Reason, Tried } from './team-trial.ts';

/** Rewrites of a scenario, nearest first, or why there are none. */
export type Found = { rewrites: Scenario[] } | { reason: Reason; detail: string };

/**
 * How far a scenario has got, as its file in the rewrites folder has it. make-legal.ts writes the
 * rewrites it found, or why there are none; kept-code.ts puts the one it chose in their place,
 * recorded, or why it chose none; and xtask has the checker play that on the engine.
 */
export type Rewrite =
  | { rewrites: Scenario[] }
  | {
      scenario: Scenario;
      recording: Recording;
      /** What goes in the scenario's file, which the recording has the hash of. */
      text: string;
      /** What goes in the recording's file. */
      recording_text: string;
      /** What to look at when reading it. */
      notes: string[];
    }
  | { reason: string; detail: string };

/** How many rewrites are enough to choose from. */
const ENOUGH = 10;

/** How many of those may differ only in what one Pokémon became. */
const MOST_FOR_ONE = 3;

/** How many times each Pokémon is looked at again after others have changed. */
const ROUNDS = 2;

/** How many of the closest arrangements are tried with other seeds, and how many seeds. */
const CLOSEST = 4;
const SEEDS = 200;

/** How many seeds are tried for a scenario about a tie. Bringing more Pokémon shuffles more of them
 * before the battle starts, so its own seed no longer gives the same order. */
const SEEDS_FOR_A_TIE = 1000;

/** The seeds that every arrangement is tried with, after the scenario's own. */
const FIRST_SEEDS = [1, 2, 3];

/** How many rewrites, those that change the least, are tried with other fillers and abilities. */
const QUIETED = 2;

/** How far off those can be with one seed to be tried with others. */
const NEARLY = 2;

/** A seed as scenarios write it. */
const seedOf = (n: number) => `sodium,${n.toString(16).padStart(32, '0')}`;

/** The most ways to choose which of several Pokémon of one species stays. */
const MOST_PLANS = 8;

/** Every way to take one from each list, up to a limit, the first of each first. */
function product<T>(lists: T[][], most: number): T[][] {
  return lists.reduce<T[][]>(
    (all, list) => all.flatMap(start => list.map(item => [...start, item])).slice(0, most),
    [[]],
  );
}

/** Rewrites that change less of what the battle uses first, otherwise in the same order. */
const byChanges = (tried: Tried[]) => tried.toSorted((a, b) => a.changes.length - b.changes.length);

/** The search for one scenario. */
class Search {
  readonly #pool: LegalPool;

  readonly #name: string;

  readonly #scenario: Scenario;

  readonly #trial: TeamTrial;

  readonly #tried = new Map<string, Tried>();

  constructor(showdown: Showdown, pool: LegalPool, original: Original, seed: number) {
    this.#pool = pool;
    this.#name = original.name;
    this.#scenario = original.scenario;
    this.#trial = new TeamTrial(showdown, pool, original, seed);
  }

  get #dex(): Dex {
    return this.#pool.validator.dex;
  }

  get #originals(): PokemonSet[] {
    return this.#scenario.players.flatMap(player => player.team);
  }

  run(): Found {
    const variants = new LegalVariants(this.#pool, new NamedThings(this.#name, this.#scenario));
    const options = this.#originals.map(set => variants.of(set));
    const problem = this.#impossible(options);

    if (problem) {
      return problem;
    }

    const plans = this.#plans(options);

    if (plans.length === 0) {
      return {
        reason: 'nobody legal has what it needs',
        detail: `Species Clause: ${options.map(o => o.needs).join('; ')}`,
      };
    }

    for (const seed of [this.#scenario.seed, ...FIRST_SEEDS.map(seedOf)]) {
      for (const plan of plans) {
        if (this.#rewrites().length < ENOUGH) {
          this.#descend(plan, seed);
        }
      }

      if (this.#rewrites().length > 0) {
        break;
      }
    }

    if (this.#rewrites().length === 0) {
      this.#trySeeds();
    }

    const first = this.#rewrites().slice(0, ENOUGH);

    if (first.length > 0) {
      const quieter = byChanges(first)
        .slice(0, QUIETED)
        .flatMap(tried => this.#quieten(tried, options));
      return {
        rewrites: byChanges([...new Set([...first, ...quieter])]).flatMap(({ rewrite }) =>
          rewrite ? [rewrite] : [],
        ),
      };
    }

    const [closest] = this.#closest();
    return closest?.problem ?? { reason: 'it goes differently', detail: 'nothing could be tried' };
  }

  /** Why no arrangement can be legal, if that shows without playing one. */
  #impossible(options: Variants[]): { reason: Reason; detail: string } | null {
    const stuck = options.find(o => o.kept.length + o.standIns.length === 0);

    if (stuck) {
      return { reason: 'nobody legal has what it needs', detail: stuck.needs };
    }

    for (const { team } of this.#scenario.players) {
      const items = team.flatMap(({ item }) => (item === null ? [] : [item]));
      const twice = items.find((item, i) => items.indexOf(item) !== i);

      if (twice !== undefined) {
        return { reason: 'Item Clause', detail: `one side has ${twice} twice` };
      }
    }

    return null;
  }

  /** For each way to choose which of a side's Pokémon of one species stays, the variants each
   * Pokémon may have. */
  #plans(options: Variants[]): PokemonSet[][][] {
    const originals = this.#originals;
    const sideOf = (i: number) => (i < this.#trial.split ? 0 : 1);
    const groups = originals.map((set, i) =>
      originals.flatMap((other, j) =>
        sideOf(i) === sideOf(j) && sameSpecies(this.#dex, set, other) ? [j] : [],
      ),
    );
    const repeated = groups.filter((group, i) => group.length > 1 && group[0] === i);
    // Whoever has more to it stays first: the item, moves that matter, and needs that are named.
    const weight = (i: number) =>
      (originals[i]?.item ? 2 : 0) + (options[i]?.standIns.length === 0 ? 100 : 0) - i / 10;
    const keepers = repeated.map(group => group.toSorted((a, b) => weight(b) - weight(a)));

    return product(keepers, MOST_PLANS)
      .map(chosen =>
        options.map(({ kept, standIns }, i) => {
          const group = repeated.findIndex(g => g.includes(i));
          return group >= 0 && chosen[group] !== i ? standIns : [...kept, ...standIns];
        }),
      )
      .filter(plan => plan.every(variants => variants.length > 0));
  }

  /** Changes one Pokémon at a time to whatever brings the battle closest. */
  #descend(plan: PokemonSet[][], seed: string) {
    const chosen = plan.map(() => 0);
    const at = (places: number[]) =>
      this.#try(
        places.map((n, i) => plan[i]?.[n] as PokemonSet),
        seed,
      );

    // Two stand-ins on a side can't be the same species either.
    for (let i = 0; i < plan.length; i += 1) {
      while (
        this.#trial.clashes(
          chosen.slice(0, i + 1).map((n, j) => plan[j]?.[n] as PokemonSet),
          i,
        ) &&
        (chosen[i] as number) + 1 < (plan[i]?.length ?? 0)
      ) {
        (chosen[i] as number) += 1;
      }
    }

    let best = at(chosen);

    for (let round = 0; round < ROUNDS; round += 1) {
      const before = best.apart;

      for (const [i, variants] of plan.entries()) {
        let same = 0;

        for (let n = 0; n < variants.length && same < MOST_FOR_ONE; n += 1) {
          const next = chosen.with(i, n);
          const tried = at(next);

          if (tried.apart < best.apart) {
            best = tried;
            chosen[i] = n;
          }

          same += tried.apart === 0 ? 1 : 0;

          if (this.#rewrites().length >= ENOUGH) {
            return;
          }
        }
      }

      if (best.apart === before || best.apart === 0) {
        return;
      }
    }
  }

  /** Tries the closest arrangements with other seeds. */
  #trySeeds() {
    // Other luck doesn't help one that can't be played.
    for (const { sets } of this.#closest()
      .filter(({ apart }) => apart < UNPLAYABLE)
      .slice(0, CLOSEST)) {
      for (let n = 1; n <= (this.#trial.tied ? SEEDS_FOR_A_TIE : SEEDS); n += 1) {
        this.#try(sets, seedOf(n));

        if (this.#rewrites().length > 0) {
          return;
        }
      }
    }
  }

  /** What's been tried, closest first, in the order it was tried where that's equal. */
  #closest(): Tried[] {
    const bySets = new Map<string, Tried>();

    for (const tried of [...this.#tried.values()].toSorted((a, b) => a.apart - b.apart)) {
      const key = JSON.stringify(tried.sets);

      if (tried.apart < Infinity && !bySets.has(key)) {
        bySets.set(key, tried);
      }
    }

    return [...bySets.values()];
  }

  /** Everything tried that gave a rewrite, in the order it was tried. */
  #rewrites(): Tried[] {
    return [...this.#tried.values()].filter(({ rewrite }) => rewrite !== null);
  }

  /** Whose fillers and abilities change what a rewrite's battle uses, by their places among both
   * sides' sets. */
  #loud({ changes }: Tried): Set<number> {
    return new Set(
      changes.map(({ before: { side, member } }) => member + side * this.#trial.split),
    );
  }

  /** Tries others for each Pokémon whose filler or ability changes what a rewrite's battle uses,
   * and gives the rewrites that change less. */
  #quieten(start: Tried, options: Variants[]): Tried[] {
    const quieter: Tried[] = [];
    let best = start;

    for (const i of this.#loud(start)) {
      const found = this.#quietenOne(best, i, options[i]?.every() ?? []);
      quieter.push(...found);
      best = byChanges([best, ...found])[0] as Tried;
    }

    return quieter;
  }

  /** The rewrites that change less with one of these sets for the Pokémon at `i`, up to a few that
   * change nothing because of it. */
  #quietenOne(start: Tried, i: number, sets: PokemonSet[]): Tried[] {
    const { species } = start.sets[i] as PokemonSet;
    const { seed } = start.rewrite as Scenario;
    const lessThanBefore = ({ changes }: Tried) => changes.length < start.changes.length;
    const found: Tried[] = [];
    const isEnough = () => found.filter(tried => !this.#loud(tried).has(i)).length >= MOST_FOR_ONE;
    const close: Tried[] = [];

    // The species it is comes first.
    for (const set of [
      ...sets.filter(other => other.species === species),
      ...sets.filter(other => other.species !== species),
    ]) {
      if (isEnough()) {
        break;
      }

      const tried = this.#try(start.sets.with(i, set), seed);

      if (lessThanBefore(tried)) {
        (tried.rewrite ? found : close).push(tried);
      }
    }

    // Some only differ in who won a tie, which another seed can settle. The species it is stays
    // nearest to the scenario, so that's worth it even if others do.
    const isLikeStart = ({ sets: tried }: Tried) => tried[i]?.species === species;

    if (!found.some(isLikeStart)) {
      const before = found.length;
      const nearest = close
        .filter(tried => tried.apart <= NEARLY && (before === 0 || isLikeStart(tried)))
        .slice(0, CLOSEST);

      for (const nearly of nearest) {
        for (let n = 1; n <= SEEDS && found.length === before; n += 1) {
          const tried = this.#try(nearly.sets, seedOf(n));

          if (tried.rewrite && lessThanBefore(tried)) {
            found.push(tried);
          }
        }
      }
    }

    return found;
  }

  /** Plays the scenario with these sets, unless that's been done. */
  #try(sets: PokemonSet[], seed: string): Tried {
    const key = JSON.stringify([seed, sets]);
    const tried = this.#tried.get(key) ?? this.#trial.play(sets, seed);
    this.#tried.set(key, tried);
    return tried;
  }
}

/** Whether both teams are legal as they are. */
export const isLegal = (pool: LegalPool, { players }: Scenario) =>
  players.every(({ team }) => pool.teamProblems(team) === null);

/** Looks for rewrites of a scenario with legal teams. */
export function findLegalTeams(
  showdown: Showdown,
  pool: LegalPool,
  original: Original,
  seed: number,
): Found {
  const found = new Search(showdown, pool, original, seed).run();

  if ('rewrites' in found) {
    for (const { players } of found.rewrites) {
      const problems = players.flatMap(({ team }) => pool.teamProblems(team) ?? []);

      if (problems.length > 0) {
        throw new Error(`${original.name}: made an illegal team: ${problems.join('; ')}`);
      }
    }
  }

  return found;
}
