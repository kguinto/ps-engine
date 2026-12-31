// Takes a scenario's rewrite written by hand, for make-legal.ts, which uses it in place of
// looking for one, and says what changed, for the report.
//
// Some scenarios can't keep their turns once both teams are legal: Revival Blessing needs a
// fainted Pokémon on the bench, and a battle that ended when a side ran out goes on with six. A
// person writes those again by hand, with other turns, and puts the whole new scenario in a hint
// file, one for each scenario, in the same layout as `parity/scenarios`:
//
//   { "why": "one line, quoted in the report", "scenario": { ...the whole new scenario... } }
//
// Hints aren't committed: once a rewrite lands, its scenario is legal, and a hint for a legal
// scenario is an error. The `why` goes in the report and the PR instead.
//
// The person writes six Pokémon a side and the seed: nothing here fills a team or tries seeds.
// What's checked before the rewrite is played is here: both teams legal, the same format, the same
// `subjects`, and an `about` that names one Pokémon each. kept-code.ts then records it, checks
// that its `expect` holds as written, and checks that it runs all the code of Showdown's that the
// scenario did, by presence rather than place (replaced-effects.ts). Unlike a rewrite make-legal
// finds, the battle isn't compared turn by turn, since its turns are meant to differ. So nothing
// is excused for its subjects, and a battle engine block is excused only as for any rewrite, or
// as one that passes over a fainted Pokémon. A hand rewrite that would lose another of the battle
// engine's blocks is refused: accepting one with a reason would be a separate decision.
//
// A hint that can't be used is an error, which stops the run: a file that isn't one, teams that
// aren't legal, or a hint for a scenario that's legal already. A rewrite that's well formed but
// doesn't test the same thing is refused, with the reason, in the report.

import { readFileSync } from 'node:fs';

import type { Rewrite } from './legal-search.ts';
import type { LegalPool } from './legal-pool.ts';
import { namesSpecies } from './rewritten-text.ts';
import type { Recording, Scenario } from './scenario.ts';

/** A rewrite written by hand, as its hint file has it. */
export interface Hint {
  /** Why the turns had to change, in one line. */
  why: string;
  scenario: Scenario;
}

/** What the report says of a rewrite written by hand that's kept. */
export interface HandReport {
  why: string;
  /** Its subjects, which are the scenario's, with how many blocks of their code ran in the
   * scenario and how many answers to their rolls, all of which run in the rewrite too. */
  subjects: { names: string[]; blocks: number; answers: number };
  /** The lines of `about` and `expect` the rewrite took away and put in. */
  about: { removed: string[]; added: string[] };
  expect: { removed: string[]; added: string[] };
  /** How many turns the scenario had, and the rewrite has. */
  turns: [number, number];
}

const SCENARIO_FIELDS = new Set([
  'about',
  'subjects',
  'expect',
  'regulation',
  'game_type',
  'patch',
  'seed',
  'players',
  'choices',
]);
const REQUIRED_FIELDS = ['about', 'expect', 'regulation', 'patch', 'seed', 'players', 'choices'];

/** A hint file, read, or an error saying what's wrong with it. */
export function readHint(file: string): Hint {
  const wrong = (problem: string) => new Error(`${file}: ${problem}`);
  let hint: unknown;

  try {
    hint = JSON.parse(readFileSync(file, 'utf8'));
  } catch (error) {
    throw wrong(`isn't JSON: ${(error as Error).message}`);
  }

  if (typeof hint !== 'object' || hint === null || Array.isArray(hint)) {
    throw wrong("isn't a hint: it should be an object with `why` and `scenario`");
  }

  const fields = Object.keys(hint);
  const others = fields.filter(field => field !== 'why' && field !== 'scenario');

  if (others.length > 0) {
    throw wrong(`has ${others.join(', ')}: a hint has only \`why\` and \`scenario\``);
  }

  const { why, scenario } = hint as Partial<Record<'why' | 'scenario', unknown>>;

  if (typeof why !== 'string' || why.trim() === '' || why.includes('\n')) {
    throw wrong('needs `why`, one line saying why the turns had to change');
  }

  if (typeof scenario !== 'object' || scenario === null || Array.isArray(scenario)) {
    throw wrong('needs `scenario`, the whole new scenario');
  }

  const unknown = Object.keys(scenario).filter(field => !SCENARIO_FIELDS.has(field));
  const absent = REQUIRED_FIELDS.filter(field => !(field in scenario));

  if (unknown.length > 0 || absent.length > 0) {
    const problems = [
      ...unknown.map(field => `has ${field}, which no scenario has`),
      ...absent.map(field => `lacks ${field}`),
    ];
    throw wrong(`its scenario ${problems.join(', ')}`);
  }

  const { players } = scenario as Partial<Scenario>;

  if (!Array.isArray(players) || players.length !== 2) {
    throw wrong('its scenario needs two players');
  }

  return { why, scenario: scenario as Scenario };
}

/** The species that `about` names more than one Pokémon of, in both teams. */
function namedTwice(pool: LegalPool, { about, players }: Scenario): string[] {
  const counts = new Map<string, number>();

  for (const { species } of players.flatMap(({ team }) => team)) {
    const name = pool.validator.dex.species.get(species).baseSpecies;
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }

  return [...counts]
    .filter(([name, count]) => count > 1 && namesSpecies(about, name))
    .map(([name]) => name)
    .toSorted();
}

/**
 * Checks a rewrite written by hand as far as it can without playing it, for kept-code.ts to play.
 *
 * @param original - the scenario as it is, which has teams that aren't legal
 * @returns the rewrite, with the hint's `why`, or why it's refused
 */
export function handRewrite(
  pool: LegalPool,
  name: string,
  original: Scenario,
  { why, scenario }: Hint,
): Rewrite {
  const problems = scenario.players.flatMap(({ team }, side) =>
    (pool.teamProblems(team) ?? []).map(problem => `p${side + 1}: ${problem}`),
  );

  if (problems.length > 0) {
    throw new Error(`${name}: the hint's teams aren't legal: ${problems.join('; ')}`);
  }

  for (const field of ['regulation', 'game_type', 'patch'] as const) {
    if (scenario[field] !== original[field]) {
      throw new Error(`${name}: the hint changes ${field}, which a rewrite keeps`);
    }
  }

  const [was, is] = [original.subjects ?? [], scenario.subjects ?? []];

  if (JSON.stringify(was) !== JSON.stringify(is)) {
    return {
      reason: 'the hand rewrite changes its subjects',
      detail: `${JSON.stringify(was)} became ${JSON.stringify(is)}`,
    };
  }

  const twice = namedTwice(pool, scenario);

  if (twice.length > 0) {
    return {
      reason: 'the hand rewrite has an about that could mean two Pokémon',
      detail: `it names ${twice.join(', ')}, and more than one Pokémon is each of those`,
    };
  }

  return { rewrites: [scenario], hand: { why } };
}

/** How many turns a recorded battle started. */
const turnsOf = ({ steps }: Recording) =>
  steps.flatMap(step => step.log).filter(line => line.startsWith('|turn|')).length;

/** The lines of `after` not in `before`, and the other way round. */
const changed = (before: string[], after: string[]) => ({
  removed: before.filter(line => !after.includes(line)),
  added: after.filter(line => !before.includes(line)),
});

/** What the report says of a rewrite written by hand. */
export function handReport(
  why: string,
  before: { scenario: Scenario; recording: Recording },
  after: { scenario: Scenario; recording: Recording },
  subjects: HandReport['subjects'],
): HandReport {
  return {
    why,
    subjects,
    about: changed([before.scenario.about], [after.scenario.about]),
    expect: changed(before.scenario.expect, after.scenario.expect),
    turns: [turnsOf(before.recording), turnsOf(after.recording)],
  };
}
