// Plays a battle on Showdown one decision at a time and writes down everything that
// happens, as a recording the engine can be compared with.
//
// For each decision it keeps the choices, every number Showdown drew, the rolls the
// engine makes too (how many results were possible, and the number), the names of
// ties and random targets (from names.ts), the log, what each side is asked next,
// and a snapshot of the state (from snapshot.ts). Lines about the server rather than
// the battle, such as timestamps, are left out of the log.
//
// A recording can be played again from its numbers instead of a seed. That's how
// the harness checks itself: each step must come out identical, and every number must
// be used. Recording and playing again share one loop, with the same checks on
// choices and the battle's end, and every way of playing a recording again (checking,
// coverage and tracing) goes through `replay`, which can call back as each step ends.
//
// Showdown is driven directly through its Battle class. Its random number generator
// is wrapped to see each number; nothing in Showdown is changed.
//
// A scenario can list choices that Showdown refuses before a step's real ones. Each is tried
// and has to be refused: the recording keeps what Showdown said, whether the choice was
// invalid or unavailable, and the request afterwards. Showdown says which kind in the error it
// sends the player, so that's where it's read from.
//
// The tracer (trace.ts) builds on this: `replay`'s hooks let it wrap more of the battle
// before it starts and take its events as each step ends, and it counts positions in the log with
// `battleLineFlags`, so that they count the same lines a recording keeps. It also
// uses `possibleResults`, so a traced roll has the same number of results as the
// recorded one.

import { isDeepStrictEqual } from 'node:util';

import { Names } from './names.ts';
import { RefusedChoice } from './refused-choice.ts';
import { UnplayableChoices } from './unplayable-choices.ts';
import type {
  Choices,
  Player,
  PokemonSet,
  Recording,
  Refusal,
  Scenario,
  Step,
} from './scenario.ts';
import type { Battle, Pokemon, Request, Showdown } from './showdown.ts';
import { formatOf } from './showdown.ts';
import { snapshot } from './snapshot.ts';

const SIDES = ['p1', 'p2'] as const;

/** A team member as Showdown wants it. Champions' Stat Points go where EVs do. */
const toShowdown = (set: PokemonSet) => ({
  name: set.nickname ?? '',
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

/** Which lines of the log are about the battle rather than the server: not the time,
 * nor the buttons asking players whether to show their teams. */
export function battleLineFlags(log: string[]): boolean[] {
  const kept: boolean[] = [];
  let i = 0;

  while (i < log.length) {
    const line = log[i] as string;

    if (line.startsWith('|split|') && /^\|uhtml(change)?\|otsrequest\|/.test(log[i + 1] ?? '')) {
      // The split line and both of its halves.
      kept.push(false, false, false);
      i += 3;
    } else {
      kept.push(!line.startsWith('|t:|'));
      i += 1;
    }
  }

  return kept.slice(0, log.length);
}

/** The log without lines about the server rather than the battle. */
export function battleLines(log: string[]): string[] {
  const kept = battleLineFlags(log);
  return log.filter((_, i) => kept[i]);
}

/**
 * How many results `random(from, to)` can give.
 *
 * @remarks
 * A `to` of 0 counts as not given, so `random(5, 0)` has 5 results, not -5. That's what
 * Showdown does: `PRNG.random` in `sim/prng.ts` tests `!to`, not `to === undefined`.
 * Testing for `undefined` here would look more careful, but would count differently
 * from Showdown.
 */
export function possibleResults(from?: number, to?: number): number {
  if (from === undefined) {
    return 0;
  }

  return to ? to - from : from;
}

/** A copy of a request, so that Showdown changing it later doesn't change the recording. */
const copyRequest = (request: Request | null) =>
  request === null ? null : (JSON.parse(JSON.stringify(request)) as unknown);

/** A battle on Showdown that's being recorded, one decision at a time. */
export class Session {
  readonly battle: Battle;

  readonly setup;

  #names: Names;

  #numbers: number[] = [];

  #rolls: [number, number][] = [];

  #teams: Pokemon[][];

  #log: string[] = [];

  #refused: Refusal[] = [];

  /** The kind of the last choice Showdown refused, from the error it sent. */
  #lastError: Refusal['kind'] | null = null;

  /**
   * With `tape`, numbers come from there instead of from the seed.
   *
   * @param watch - called with the battle and its names once the teams are in, before
   * the battle starts, so that it can wrap more of Showdown's methods
   */
  constructor(
    showdown: Showdown,
    scenario: Pick<Scenario, 'regulation' | 'game_type' | 'seed' | 'players'>,
    tape?: Iterator<number>,
    watch?: (battle: Battle, names: Names) => void,
  ) {
    const prng = new showdown.PRNG(scenario.seed);
    const draw = prng.rng.next.bind(prng.rng);

    prng.rng.next = () => {
      let number;

      if (tape) {
        const next = tape.next();

        if (next.done === true) {
          throw new Error('ran out of recorded numbers');
        }

        number = next.value;
      } else {
        number = draw();
      }

      this.#numbers.push(number);
      return number;
    };

    const random = prng.random.bind(prng);

    prng.random = (from, to) => {
      const result = random(from, to);
      this.#names.drew();

      if (this.#names.source === 'roll') {
        this.#rolls.push([possibleResults(from, to), this.#numbers.at(-1) as number]);
      }

      return result;
    };

    const formatid = formatOf(showdown, scenario.regulation, scenario.game_type).id;
    this.battle = new showdown.Battle({ formatid, prng });
    this.#names = new Names(this.battle);
    // Adding the second player starts the battle, so look at the Pokémon before then.
    const [p1, p2] = scenario.players;
    const add = (side: string, player: Player) =>
      this.battle.setPlayer(side, { name: player.name, team: player.team.map(toShowdown) });
    const start = this.battle as unknown as { start(): void };
    const run = start.start.bind(start);
    start.start = () => {};
    add('p1', p1);
    add('p2', p2);
    this.#teams = this.battle.sides.map(side => [...side.pokemon]);
    this.setup = snapshot(this.battle, this.#teams);
    // Showdown sends a refused choice's error to its player, saying which kind it is.
    const send = this.battle.send.bind(this.battle);

    this.battle.send = (type, data) => {
      const kind = /\|error\|\[(\w+) choice\]/.exec(String(data))?.[1]?.toLowerCase();

      if (type === 'sideupdate' && (kind === 'invalid' || kind === 'unavailable')) {
        this.#lastError = kind;
      }

      send(type, data);
    };

    watch?.(this.battle, this.#names);
    run();
  }

  request(side: 'p1' | 'p2'): Request | null {
    return this.battle.sides[side === 'p1' ? 0 : 1]?.activeRequest ?? null;
  }

  /** Tries the choices a scenario says Showdown refuses, then makes both sides' choices.
   * Throws if Showdown accepts one it should refuse, or refuses one it should accept. The
   * session can't be used afterwards, since Showdown has changed its state. */
  choose(choices: Choices) {
    for (const refused of choices.refused ?? []) {
      const tried = SIDES.flatMap(side => {
        const choice = refused[side];
        return choice === undefined ? [] : [{ side, choice }];
      });

      if (tried.length !== 1) {
        throw new UnplayableChoices("each refused choice is one side's");
      }

      const [{ side, choice }] = tried as [{ side: 'p1' | 'p2'; choice: string }];
      this.#lastError = null;

      if (this.battle.choose(side, choice)) {
        throw new UnplayableChoices(`Showdown accepted ${side}'s "${choice}"`);
      }

      const kind = this.#lastError;

      // Showdown says which kind in its error's text, so if that changes, stop rather than
      // guess.
      if (kind === null) {
        throw new UnplayableChoices(`Showdown refused ${side}'s "${choice}" without saying how`);
      }

      const error = this.battle.sides[side === 'p1' ? 0 : 1]?.choice.error ?? '';
      this.#refused.push({
        side,
        choice,
        kind,
        error,
        request: copyRequest(this.request(side)),
      });
    }

    for (const side of SIDES) {
      const choice = choices[side];

      if (choice !== undefined && !this.battle.choose(side, choice)) {
        const { error } = this.battle.sides[side === 'p1' ? 0 : 1]?.choice ?? {};
        throw new RefusedChoice(side, choice, error ?? 'refused');
      }
    }
  }

  /** Everything since the last call. */
  take(choices: Choices): Step {
    const all = battleLines(this.battle.log);

    // Showdown edits lines it wrote earlier, such as adding "[miss]". If it ever edited
    // one from an earlier step, that step's recording would be wrong.
    if (!isDeepStrictEqual(all.slice(0, this.#log.length), this.#log)) {
      throw new Error('Showdown changed a line from an earlier step');
    }

    const log = all.slice(this.#log.length);
    this.#log = all;
    const numbers = this.#numbers;
    const rolls = this.#rolls;
    const refused = this.#refused;
    this.#numbers = [];
    this.#rolls = [];
    this.#refused = [];
    return {
      choices,
      numbers,
      rolls,
      ...this.#names.take(),
      log,
      requests: { p1: copyRequest(this.request('p1')), p2: copyRequest(this.request('p2')) },
      state: snapshot(this.battle, this.#teams),
      ...(refused.length > 0 && { refused }),
    };
  }

  get winner(): string | null {
    return this.battle.ended ? (this.battle.winner ?? '') : null;
  }
}

/** Where a recording came from. */
export interface Source {
  /** The Showdown commit. */
  showdown: string;
  /** The scenario's hash. */
  scenario: string;
}

/**
 * Makes a scenario's choices in a session, one step at a time. Before each, checks that the
 * battle isn't over and that the step asks just the sides that choose. `take` ends each step,
 * starting with the one before any choice. If it returns a difference, play stops there and
 * returns it.
 */
function play(
  session: Session,
  scenario: Scenario,
  take: (choices: Choices, index: number) => string | null,
): string | null {
  let different = take({}, 0);

  for (const [i, choices] of scenario.choices.entries()) {
    if (different) {
      return different;
    }

    if (session.battle.ended) {
      throw new UnplayableChoices('the scenario goes on after the battle is over');
    }

    const asked = SIDES.filter(side => !session.request(side)?.wait);
    const chosen = SIDES.filter(side => choices[side] !== undefined);

    if (!isDeepStrictEqual(asked, chosen)) {
      throw new UnplayableChoices(
        `step ${i + 1} asks ${asked.join(' and ')}, not ${chosen.join(' and ')}`,
      );
    }

    session.choose(choices);
    different = take(choices, i + 1);
  }

  return different;
}

/** Plays a scenario. With `tape`, uses those numbers rather than the seed. `watch` is called
 * before the battle starts, as in {@link Session}. */
export function record(
  showdown: Showdown,
  scenario: Scenario,
  source: Source,
  tape?: Iterator<number>,
  watch?: (battle: Battle, names: Names) => void,
): Recording {
  const session = new Session(showdown, scenario, tape, watch);
  const steps: Step[] = [];
  play(session, scenario, choices => {
    steps.push(session.take(choices));
    return null;
  });
  return { ...source, setup: session.setup, steps, winner: session.winner };
}

/**
 * Plays a recording again from its numbers, and returns the first difference.
 *
 * @remarks
 * It's played as a scenario is recorded, with the same checks, and each step is compared as
 * soon as it ends, so the difference named is in the first step that differs. Then come any
 * numbers left unused, and the rest of the recording, such as the winner. Tracing (trace.ts)
 * plays recordings here too, so a check added here applies to both.
 *
 * @param watch - called before the battle starts, as in {@link Session}
 * @param stepEnds - called as each step ends, before the session takes it and forgets its
 * names
 */
export function replay(
  showdown: Showdown,
  scenario: Scenario,
  recording: Recording,
  watch?: (battle: Battle, names: Names) => void,
  stepEnds?: () => void,
): string | null {
  const numbers = recording.steps.flatMap(step => step.numbers);
  const tape = numbers[Symbol.iterator]();
  // A different seed, so that a number from the wrong place can't go unnoticed.
  const session = new Session(showdown, { ...scenario, seed: 'sodium,0' }, tape, watch);
  const steps: Step[] = [];
  const different = play(session, scenario, (choices, i) => {
    stepEnds?.();
    const step = session.take(choices);
    steps.push(step);
    return difference(recording.steps[i], step, `/steps/${i}`);
  });

  if (different) {
    return different;
  }

  if (!tape.next().done) {
    return 'not every recorded number was used';
  }

  const { showdown: commit, scenario: hash } = recording;
  const again = {
    showdown: commit,
    scenario: hash,
    setup: session.setup,
    steps,
    winner: session.winner,
  };
  return difference(recording, again);
}

/** Where two values first differ, as a path. */
export function difference(a: unknown, b: unknown, path = ''): string | null {
  if (isDeepStrictEqual(a, b)) {
    return null;
  }

  if (a && b && typeof a === 'object' && typeof b === 'object') {
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const inner = difference(
        (a as Record<string, unknown>)[key],
        (b as Record<string, unknown>)[key],
        `${path}/${key}`,
      );

      if (inner) {
        return inner;
      }
    }

    return `${path}: the same parts in a different order`;
  }

  return `${path}: ${JSON.stringify(a)} became ${JSON.stringify(b)}`;
}
