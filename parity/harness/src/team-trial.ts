// Plays a scenario with one choice of legal teams, and says whether it went the same way.
//
// It fills both teams up to six, plays the scenario's choices with them (full-team-choices.ts),
// compares the battle with the scenario's (same-battle.ts), and writes its `expect` and `about`
// again (rewritten-text.ts). The result is a rewrite, or why there's none and how far off it was,
// which legal-search.ts goes by as it decides which teams to try next.
//
// The Pokémon that fill the teams are quiet ones picked at random, from a number made from the
// scenario's name and the run's seed, so the same run always gives the same teams.
//
// It also says what quieter-rewrites.ts goes by to choose between rewrites: what the replacements
// change of what the battle uses (battle-uses.ts), and which of them are now a species that the
// other side has too, which reads as if one Pokémon fought itself. A hit whose target's types
// would have blocked it, but don't any more, or the other way round, isn't something to choose
// by: the log can't show it, so it's refused as going differently.

import { createHash } from 'node:crypto';

import { changedUses, watchBattleUses } from './battle-uses.ts';
import type { BattleUse, ChangedUse } from './battle-uses.ts';
import { benchMember } from './fillers.ts';
import { playWithFullTeams } from './full-team-choices.ts';
import type { FullTeamBattle } from './full-team-choices.ts';
import type { LegalPool } from './legal-pool.ts';
import { sameSpecies } from './legal-variants.ts';
import { NamedThings } from './named-things.ts';
import { Picker } from './picker.ts';
import { replay } from './playback.ts';
import { RefusedChoice } from './refused-choice.ts';
import { aboutText, expectedText, namesSpecies, writtenAt } from './rewritten-text.ts';
import type { Written } from './rewritten-text.ts';
import { compareBattles } from './same-battle.ts';
import type { PokemonSet, Recording, Scenario, Step } from './scenario.ts';
import type { Dex, Showdown } from './showdown.ts';
import { UnplayableChoices } from './unplayable-choices.ts';

/** A scenario with its name and what Showdown did in it. */
export interface Original {
  name: string;
  scenario: Scenario;
  recording: Recording;
}

/** Why a scenario has no rewrite, from the first of these that applies. */
export type Reason =
  | 'nobody legal has what it needs'
  | 'Item Clause'
  | 'it ends sooner than a full team can'
  | "it can't be played with full teams"
  | 'it goes differently'
  | 'the log lacks what it expects'
  | 'its about could mean two Pokémon';

/** How far apart counts as a battle that can't be played. */
export const UNPLAYABLE = 1000;

/** How a battle went with one arrangement of sets. */
export interface Tried {
  sets: PokemonSet[];
  /** How far from the scenario's, or 0 if it's the same. */
  apart: number;
  problem: { reason: Reason; detail: string } | null;
  rewrite: Scenario | null;
  /** What its replacements change of what the battle uses. */
  changes: ChangedUse[];
  /** The places, among both sides' sets, of those that are now a species the other side has too,
   * where the scenario didn't have it on both sides. */
  mirrored: number[];
}

/** Which purpose the bench's picks are for, so that they don't repeat a random battle's. */
const PICKS_FOR_BENCH = 2;

/** A number from a scenario's name, always the same. */
const numberOf = (name: string) => createHash('sha256').update(name).digest().readUInt32BE();

/** Plays one scenario with whatever teams it's given. */
export class TeamTrial {
  readonly #showdown: Showdown;

  readonly #pool: LegalPool;

  readonly #name: string;

  readonly #scenario: Scenario;

  readonly #recording: Recording;

  readonly #seed: number;

  readonly #before: Written[][];

  /** What the scenario's battle uses. */
  readonly #uses: BattleUse[];

  /** The dex numbers of the species its `about` names. */
  readonly #named: Set<number>;

  /** Whether the scenario is about a tie, so that its ties have to stay. */
  readonly tied: boolean;

  /** How many Pokémon the first side had. */
  readonly split: number;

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
    this.#named = new Set(
      pool.species
        .map(id => this.#dex.species.get(id))
        .filter(({ baseSpecies }) => namesSpecies(scenario.about, baseSpecies))
        .map(({ num }) => num),
    );
    this.split = scenario.players[0].team.length;
    this.#uses = this.#usesOf();
    this.tied = /\b(?:tie[ds]?|tying|same speed)\b/i.test(
      `${name.replaceAll('-', ' ')} ${scenario.about}`,
    );
  }

  /**
   * What the scenario's battle uses, found by playing it again.
   *
   * A recording that doesn't play back on its own build is stale, or the harness is broken, and
   * `cargo xtask parity check` fails on it too. So this stops the whole run rather than calling
   * the scenario one that can't be rewritten, which would hide it among those that truly can't,
   * as kept-code.ts does for the same reason.
   */
  #usesOf(): BattleUse[] {
    let uses: BattleUse[] = [];
    const different = replay(this.#showdown, this.#scenario, this.#recording, battle => {
      uses = watchBattleUses(battle, this.#members);
    });

    if (different) {
      throw new Error(`${this.#name} doesn't play back as recorded: ${different}`);
    }

    return uses;
  }

  /** How many Pokémon each side had. */
  get #members(): [number, number] {
    const [red, blue] = this.#scenario.players;
    return [red.team.length, blue.team.length];
  }

  get #dex(): Dex {
    return this.#pool.validator.dex;
  }

  #nameOf(move: string): string {
    return this.#dex.moves.get(move).name;
  }

  #written(step: Step): Written[][] {
    return writtenAt(
      step,
      move => this.#nameOf(move),
      species => this.#dex.species.get(species).baseSpecies,
      ability => this.#dex.abilities.get(ability).name,
    );
  }

  /** Whether the Pokémon at `i` has the species of one before it on its side. */
  clashes(sets: PokemonSet[], i: number): boolean {
    const from = i < this.split ? 0 : this.split;
    return sets.slice(from, i).some(other => sameSpecies(this.#dex, other, sets[i] as PokemonSet));
  }

  /** Plays the scenario with these sets, both sides' together, and this seed. */
  play(sets: PokemonSet[], seed: string): Tried {
    const failed = (apart: number, reason: Reason, detail: string): Tried => ({
      sets,
      apart,
      problem: { reason, detail },
      rewrite: null,
      changes: [],
      mirrored: this.#mirrored(sets),
    });

    if (sets.some((_, i) => this.clashes(sets, i))) {
      return failed(Infinity, 'it goes differently', 'Species Clause');
    }

    const filled = this.#fill(sets, seed);
    let battle: FullTeamBattle;
    let uses: BattleUse[] = [];

    try {
      battle = playWithFullTeams(
        this.#showdown,
        filled,
        this.#recording,
        this.#members,
        started => {
          uses = watchBattleUses(started, this.#members);
        },
      );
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
      { nameOf: (kind, id) => this.#dex[kind].get(id).name, withTies: this.tied },
    );

    const others = changedUses(this.#uses, uses);

    if (this.#recording.winner !== null && battle.winner === null) {
      return failed(500 + apart, 'it ends sooner than a full team can', first ?? '');
    }

    if (first !== null) {
      return { ...failed(apart, 'it goes differently', first), changes: others };
    }

    // Where the hit isn't there at all, the outline says so.
    const immunity = others.find(({ before, after: now }) => before.what === 'immunity' && now);

    if (immunity) {
      const { before, after: now } = immunity;
      const detail = `a hit on ${this.#before[before.side]?.[before.member]?.name ?? 'a Pokémon'} was ${before.used} by its types, and is now ${now?.used ?? ''}`;
      return { ...failed(1, 'it goes differently', detail), changes: others };
    }

    const log = battle.steps.flatMap(steps => steps.flatMap(step => step.log)).join('\n');
    const expect = expectedText(this.#scenario.expect, log, this.#before, after);

    if ('missing' in expect) {
      return failed(0.5, 'the log lacks what it expects', expect.missing);
    }

    const about = aboutText(this.#scenario.about, this.#before, after);

    if (about === null) {
      return failed(0.25, 'its about could mean two Pokémon', this.#scenario.about);
    }

    return {
      sets,
      apart: 0,
      problem: null,
      rewrite: { ...filled, about, expect: expect.texts, choices: battle.choices },
      changes: others,
      mirrored: this.#mirrored(sets),
    };
  }

  /** The places of those that are now a species the other side has too, unless the scenario had
   * that species on both sides. Only the scenario's Pokémon count, not those that fill a team. */
  #mirrored(sets: PokemonSet[]): number[] {
    const sideOf = (i: number) => (i < this.split ? 0 : 1);
    const numbers = sets.map(set => this.#numberOf(set));
    const before = this.#scenario.players.flatMap(({ team }) =>
      team.map(set => this.#numberOf(set)),
    );
    const on = (list: number[], side: number) => list.filter((_, j) => sideOf(j) === side);
    return numbers.flatMap((num, i) => {
      const [own, other] = [sideOf(i), 1 - sideOf(i)];
      const already = on(before, own).includes(num) && on(before, other).includes(num);
      return num !== before[i] && on(numbers, other).includes(num) && !already ? [i] : [];
    });
  }

  /** Each side's own Pokémon. */
  #teams(sets: PokemonSet[]): PokemonSet[][] {
    return [sets.slice(0, this.split), sets.slice(this.split)];
  }

  #numberOf({ species }: PokemonSet): number {
    return this.#dex.species.get(species).num;
  }

  /**
   * The scenario with these sets, and its teams filled up to six. No Pokémon that fills one has a
   * name that its `about` has, or will have once it's written again, nor a move or ability that the
   * scenario names, if there's another.
   */
  #fill(sets: PokemonSet[], seed: string): Scenario {
    const pick = new Picker(
      this.#showdown,
      PICKS_FOR_BENCH,
      (numberOf(this.#name) + this.#seed) % 2 ** 32,
    );
    const teams = this.#teams(sets);
    const [red, blue] = this.#scenario.players;
    const standIns = sets.filter((_, i) =>
      namesSpecies(this.#scenario.about, this.#before.flat()[i]?.species as string),
    );
    const things = new NamedThings(this.#name, this.#scenario);
    const named = [...this.#named, ...standIns.map(set => this.#numberOf(set))];

    for (const team of teams) {
      while (team.length < this.#pool.validator.ruleTable.minTeamSize) {
        const taken = new Set([...named, ...team.map(set => this.#numberOf(set))]);
        team.push(benchMember(pick, this.#pool, taken, things));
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
