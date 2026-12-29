// Looks for legal teams that play a scenario the same way.
//
// legal-variants.ts lists what each Pokémon could become. This tries them together: it starts
// with the nearest variant of each, changes one Pokémon at a time to whatever brings the battle
// closest to the scenario's, and stops when the two battles' outlines (battle-outline.ts) are the
// same. Where a team has a species twice, one of them has to change, and either is tried. If the
// scenario's own seed doesn't work for any, the closest few are tried with other seeds.
//
// Teams are filled up to six with quiet Pokémon picked at random, from a number made from the
// scenario's name and the run's seed, so the same run always gives the same teams.
//
// It gives several rewrites if it finds them, nearest first, for kept-code.ts to choose from, since
// it can't see here whether a rewrite runs the same code. Or it says why there are none.

import { createHash } from 'node:crypto';

import { playWithFullTeams } from './full-team-choices.ts';
import type { FullTeamBattle } from './full-team-choices.ts';
import { LegalVariants, sameSpecies } from './legal-variants.ts';
import type { Variants } from './legal-variants.ts';
import type { LegalPool } from './legal-sets.ts';
import { NamedThings } from './named-things.ts';
import { Picker } from './picker.ts';
import { benchMember } from './quiet-sets.ts';
import { RefusedChoice } from './refused-choice.ts';
import type { PokemonSet, Recording, Scenario, Step } from './scenario.ts';
import type { Dex, Showdown } from './showdown.ts';
import { compareBattles } from './same-battle.ts';
import { aboutText, expectedText, writtenAt } from './rewritten-text.ts';
import type { Written } from './rewritten-text.ts';
import { UnplayableChoices } from './unplayable-choices.ts';

/** Why a scenario has no rewrite, from the first of these that applies. */
export type Reason =
  | 'nobody legal has what it needs'
  | 'Item Clause'
  | 'it ends sooner than a full team can'
  | "it can't be played with full teams"
  | 'it goes differently'
  | 'the log lacks what it expects'
  | 'its about names a Pokémon that became two';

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

/** How far apart counts as a battle that can't be played. */
const UNPLAYABLE = 1000;

/** The seeds that every arrangement is tried with, after the scenario's own. */
const FIRST_SEEDS = [1, 2, 3];

/** A seed as scenarios write it. */
const seedOf = (n: number) => `sodium,${n.toString(16).padStart(32, '0')}`;

/** The most ways to choose which of several Pokémon of one species stays. */
const MOST_PLANS = 8;

/** Which purpose the bench's picks are for, so that they don't repeat a random battle's. */
const PICKS_FOR_BENCH = 2;

/** A number from a scenario's name, always the same. */
const numberOf = (name: string) => createHash('sha256').update(name).digest().readUInt32BE();

/** Every way to take one from each list, up to a limit, the first of each first. */
function product<T>(lists: T[][], most: number): T[][] {
  return lists.reduce<T[][]>(
    (all, list) => all.flatMap(start => list.map(item => [...start, item])).slice(0, most),
    [[]],
  );
}

/** How a battle went with one arrangement of sets. */
interface Tried {
  sets: PokemonSet[];
  /** How far from the scenario's, or 0 if it's the same. */
  apart: number;
  problem: { reason: Reason; detail: string } | null;
  rewrite: Scenario | null;
}

/** The search for one scenario. */
class Search {
  readonly #showdown: Showdown;

  readonly #pool: LegalPool;

  readonly #name: string;

  readonly #scenario: Scenario;

  readonly #recording: Recording;

  readonly #seed: number;

  readonly #before: Written[][];

  /** Whether the scenario is about a tie, so that its ties have to stay. */
  readonly #tied: boolean;

  readonly #tried = new Map<string, Tried>();

  constructor(
    showdown: Showdown,
    pool: LegalPool,
    { name, scenario, recording }: Original,
    seed: number,
  ) {
    this.#showdown = showdown;
    this.#pool = pool;
    this.#name = name;
    this.#scenario = scenario;
    this.#recording = recording;
    this.#seed = seed;
    this.#before = this.#written(recording.steps[0] as Step);
    this.#tied = /\b(?:tie[ds]?|tying|same speed)\b/i.test(
      `${name.replaceAll('-', ' ')} ${scenario.about}`,
    );
  }

  get #dex(): Dex {
    return this.#pool.validator.dex;
  }

  #nameOf(move: string): string {
    return this.#dex.moves.get(move).name;
  }

  #written(step: Step): Written[][] {
    return writtenAt(step, move => this.#nameOf(move));
  }

  get #originals(): PokemonSet[] {
    return this.#scenario.players.flatMap(player => player.team);
  }

  /** How many Pokémon the first side had. */
  get #split(): number {
    return this.#scenario.players[0].team.length;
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

    const rewrites = this.#rewrites().slice(0, ENOUGH);

    if (rewrites.length > 0) {
      return { rewrites };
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
    const sideOf = (i: number) => (i < this.#split ? 0 : 1);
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
        this.#clashes(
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
      for (let n = 1; n <= (this.#tied ? SEEDS_FOR_A_TIE : SEEDS); n += 1) {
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

  #rewrites(): Scenario[] {
    return [...this.#tried.values()].flatMap(({ rewrite }) => (rewrite ? [rewrite] : []));
  }

  /** Whether the Pokémon at `i` has the species of one before it on its side. */
  #clashes(sets: PokemonSet[], i: number): boolean {
    const from = i < this.#split ? 0 : this.#split;
    return sets.slice(from, i).some(other => sameSpecies(this.#dex, other, sets[i] as PokemonSet));
  }

  /** Plays the scenario with these sets, unless that's been done. */
  #try(sets: PokemonSet[], seed: string): Tried {
    const key = JSON.stringify([seed, sets]);
    const tried = this.#tried.get(key) ?? this.#play(sets, seed);
    this.#tried.set(key, tried);
    return tried;
  }

  #play(sets: PokemonSet[], seed: string): Tried {
    const failed = (apart: number, reason: Reason, detail: string): Tried => ({
      sets,
      apart,
      problem: { reason, detail },
      rewrite: null,
    });

    if (sets.some((_, i) => this.#clashes(sets, i))) {
      return failed(Infinity, 'it goes differently', 'Species Clause');
    }

    const filled = this.#fill(sets, seed);
    let battle: FullTeamBattle;

    try {
      battle = playWithFullTeams(this.#showdown, filled, this.#recording, [
        this.#split,
        sets.length - this.#split,
      ]);
    } catch (error) {
      if (error instanceof RefusedChoice || error instanceof UnplayableChoices) {
        return failed(UNPLAYABLE, "it can't be played with full teams", error.message);
      }

      throw error;
    }

    const after = this.#written(battle.steps[0]?.[0] as Step);
    const { apart, first } = compareBattles(
      {
        teams: this.#scenario.players.map(({ team }) => team),
        names: this.#before.map(side => side.map(p => p.name)),
        recording: this.#recording,
      },
      { teams: this.#teams(sets), names: after.map(side => side.map(p => p.name)), battle },
      { nameOf: (kind, id) => this.#dex[kind].get(id).name, withTies: this.#tied },
    );

    if (this.#recording.winner !== null && battle.winner === null) {
      return failed(500 + apart, 'it ends sooner than a full team can', first ?? '');
    }

    if (first !== null) {
      return failed(apart, 'it goes differently', first);
    }

    const log = battle.steps.flatMap(steps => steps.flatMap(step => step.log)).join('\n');
    const expect = expectedText(this.#scenario.expect, log, this.#before, after);

    if ('missing' in expect) {
      return failed(0.5, 'the log lacks what it expects', expect.missing);
    }

    const about = aboutText(this.#scenario.about, this.#before, after);

    if (about === null) {
      return failed(0.25, 'its about names a Pokémon that became two', this.#scenario.about);
    }

    return {
      sets,
      apart: 0,
      problem: null,
      rewrite: { ...filled, about, expect: expect.texts, choices: battle.choices },
    };
  }

  /** Each side's own Pokémon. */
  #teams(sets: PokemonSet[]): PokemonSet[][] {
    return [sets.slice(0, this.#split), sets.slice(this.#split)];
  }

  /** The scenario with these sets, and its teams filled up to six. */
  #fill(sets: PokemonSet[], seed: string): Scenario {
    const pick = new Picker(
      this.#showdown,
      PICKS_FOR_BENCH,
      (numberOf(this.#name) + this.#seed) % 2 ** 32,
    );
    const teams = this.#teams(sets);
    const [red, blue] = this.#scenario.players;

    for (const team of teams) {
      while (team.length < this.#pool.validator.ruleTable.minTeamSize) {
        const taken = new Set(team.map(set => this.#dex.species.get(set.species).num));
        team.push(benchMember(pick, this.#pool, taken));
      }
    }

    return {
      ...this.#scenario,
      seed,
      players: [
        { ...red, team: teams[0] as PokemonSet[] },
        { ...blue, team: teams[1] as PokemonSet[] },
      ],
    };
  }
}

/** A scenario with its name and what Showdown did in it. */
export interface Original {
  name: string;
  scenario: Scenario;
  recording: Recording;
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
