// Writes `exercised.json`: which code of effects, and of Showdown's battle engine, the
// scenarios run, and which blocks of it they never reach. `cargo xtask parity coverage` runs
// it, and so does recording everything. It goes in the status folder it's given,
// `.cache/parity/status/`, which Git ignores, since CI makes it for each commit.
//
// It also writes `verified.json` there, the same from only the scenarios the engine matches,
// as `status.json` in that folder has them, so it has to be up to date first. That's what the checker
// counts as verified. Of the effects, it only has those a matching scenario runs.
//
// It says what the scenarios exercise, not whether the engine gets it right. Only
// Showdown is involved: if no scenario reaches some code, matching every one says
// nothing about it. The battle engine's code that's about one effect counts towards that
// effect (engine-effects.ts), both here and where the exclusions are checked.
//
// Random battles are played too, but don't count: they run an effect by chance, not to test
// it. The file has how many ran each effect, as a place to look for an example. They also
// check the exclusions, which are wrong if any battle at all reaches one.
//
// Each effect also has the scenarios that name it as a subject, rather than only running
// it. It fails if a scenario names an effect that doesn't run in it.
//
// An effect that rolls has the outcomes of its rolls: which ways they went in a scenario, and
// which they never have (outcome-report.ts). The battle engine's own rolls, such as accuracy,
// crits and the damage roll, are under a top-level `outcomes` rather than in `engine`, because
// they're counted for the engine as a whole rather than for one of its classes, as `engine`'s
// code is (outcomes.ts says why).
//
// Only battles on the newest version of Showdown are counted. They're shared between threads, and
// the result doesn't depend on how many there are.
//
// It then prints totals, and the effects that no longer run in any scenario, compared with
// the file it replaces.
//
// It also writes the engine's list of effects that have code (effect-list.ts), since it
// finds them anyway. That list doesn't depend on the battles.
//
// usage: node parity/harness/src/coverage.ts <versions> <game data> <parity folder>
//          <random folder> <exclusions> <effect list> <status folder>
//
// <versions> is JSON: the Showdown builds there are, oldest first. <game data> is
// ps-data's `data` folder. <effect list> is the file the engine's list goes in. <status
// folder> has `status.json`, and gets `exercised.json` and `verified.json`.
// <exclusions> is a JSON file: what's in `parity/coverage-excluded.toml`, which is left
// out. It fails if any of that has run, or needs something that Showdown has never had.

import { existsSync, globSync, readFileSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { join } from 'node:path';
import { Worker } from 'node:worker_threads';

import { newestBuild, readBuilds } from './builds.ts';
import { addRan } from './code-blocks.ts';
import type { Ran } from './code-blocks.ts';
import { writeEffectList } from './effect-list.ts';
import { MOST_USES, reportEffects } from './effect-report.ts';
import { countTowardsEffects } from './engine-effects.ts';
import type { EffectReport } from './effect-report.ts';
import { exclusionProblems, outcomeExclusionProblems, unknownNeeds } from './exclusions.ts';
import type { Exclusion } from './exclusions.ts';
import type { Battle, Job, Measured, Uses } from './measure.ts';
import { addTallies, countOutcomes } from './outcome-report.ts';
import type { Tallies } from './outcome-report.ts';
import type { Recording, Scenario } from './scenario.ts';
import { blocksIn, reportScenarios, reportText, usesIn } from './scenario-report.ts';
import { loadShowdown } from './showdown.ts';

/** The part of `exercised.json` that's compared with the file it replaces. */
interface Report {
  effects: Record<string, EffectReport>;
}

/** A thread takes about a second to load Showdown, so more than this gains little. */
const MOST_THREADS = 8;

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const [versionsJson, gameData, parity, randomFolder, exclusions, effectList, statusFolder] =
  process.argv.slice(2);

if (
  !versionsJson ||
  !gameData ||
  !parity ||
  !randomFolder ||
  !exclusions ||
  !effectList ||
  !statusFolder
) {
  throw new Error(
    'usage: coverage.ts <versions> <game data> <parity> <random> <exclusions> <effect list> <status folder>',
  );
}

const version = newestBuild(readBuilds(versionsJson));

const run = (job: Job) =>
  new Promise<Measured>((resolve, reject) => {
    const worker = new Worker(new URL('measure.ts', import.meta.url), { workerData: job });
    worker.once('message', resolve);
    worker.once('error', reject);
  });

const everyScenario = globSync('scenarios/**/*.json', { cwd: parity })
  .toSorted()
  .map(file => ({
    name: file.replace(/^scenarios.(.*)\.json$/, '$1').replaceAll('\\', '/'),
    scenario: join(parity, file),
    recording: join(parity, file.replace(/^scenarios/, 'recordings')),
  }));
const statusFile = join(statusFolder, 'status.json');
const verdicts = existsSync(statusFile)
  ? (JSON.parse(readFileSync(statusFile, 'utf8')) as { scenarios: Record<string, string> })
      .scenarios
  : {};
const scenarios = everyScenario
  .filter(({ recording }) => {
    const { showdown } = JSON.parse(readFileSync(recording, 'utf8')) as Recording;
    return showdown === version.commit;
  })
  .map(scenario => ({ ...scenario, matches: verdicts[scenario.name] === 'match' }));
const random: Battle[] = globSync('*.json', { cwd: randomFolder })
  .toSorted()
  .map(file => ({ random: join(randomFolder, file) }));
const battles: Battle[] = [...scenarios, ...random];
const threads = Math.min(availableParallelism(), MOST_THREADS);
const results = await Promise.all(
  Array.from({ length: threads }, (_, part) =>
    run({
      showdown: version.dir,
      gameData,
      regulation: version.regulation,
      battles: battles.filter((_battle, i) => i % threads === part),
    }),
  ),
);

const ran: Ran = new Map();
const ranInScenarios: Ran = new Map();
const ranInMatching: Ran = new Map();
const uses = new Map<string, Uses>();
const tallies: Tallies = new Map();

for (const result of results) {
  addRan(ran, result.ran);
  addRan(ranInScenarios, result.ranInScenarios);
  addRan(ranInMatching, result.ranInMatching);
  addTallies(tallies, result.outcomes);

  for (const [effect, more] of result.uses) {
    const { scenarios: s, random: r } = uses.get(effect) ?? { scenarios: [], random: 0 };
    uses.set(effect, { scenarios: [...s, ...more.scenarios], random: r + more.random });
  }
}

const {
  callbacks,
  withoutCode,
  handledElsewhere,
  engine: methods,
  generation,
} = results[0] as Measured;
const excluded = JSON.parse(readFileSync(exclusions, 'utf8')) as Exclusion[];
// Made as `exercised.json` is, so that each exclusion is checked where it lists the block.
const effectsAnywhere = reportEffects({ callbacks, withoutCode, generation, uses, ran });
const engineAnywhere = reportEffects({ callbacks: methods, generation, uses, ran });
countTowardsEffects(engineAnywhere, effectsAnywhere, excluded, {
  engine: methods,
  generation,
  ran,
});
const problems = [
  ...unknownNeeds(loadShowdown(version.dir).Dex.mod('champions'), excluded),
  ...exclusionProblems({ ...effectsAnywhere, ...engineAnywhere }, excluded),
  ...outcomeExclusionProblems(tallies, excluded),
];

if (problems.length > 0) {
  throw new Error(`parity/coverage-excluded.toml is wrong:\n${problems.join('\n')}`);
}

// Including those for older patches, whose subjects can't be checked, so they're reported.
const subjects = new Map(
  everyScenario.map(({ name, scenario }) => {
    const { subjects: names } = JSON.parse(readFileSync(scenario, 'utf8')) as Scenario;
    return [name, names ?? []];
  }),
);
const measures = { callbacks, withoutCode, engine: methods, generation, tallies, excluded };
const exercised = reportScenarios({
  ...measures,
  ran: ranInScenarios,
  uses,
  seenIn: 'scenarios',
  subjects,
});

if (exercised.problems.length > 0) {
  throw new Error(`some scenarios have the wrong subjects:\n${exercised.problems.join('\n')}`);
}

const damageMissing = exercised.outcomes.damage?.missing;

// Random battles count towards it, and draw thousands, so this means they aren't sampling it.
if (damageMissing) {
  throw new Error(`the damage roll never gave ${damageMissing.join(', ')}, even in random battles`);
}

const matched = new Set(scenarios.filter(s => s.matches).map(s => s.name));
const verified = reportScenarios({
  ...measures,
  ran: ranInMatching,
  uses: usesIn(uses, matched),
  seenIn: 'matching',
  subjects: new Map([...subjects].filter(([name]) => matched.has(name))),
  spans: true,
});
const { effects, engine } = exercised;

writeEffectList(effectList, callbacks, handledElsewhere);

const output = join(statusFolder, 'exercised.json');
const before = existsSync(output)
  ? (JSON.parse(readFileSync(output, 'utf8')) as Report).effects
  : {};
writeFileSync(
  output,
  reportText(
    { showdown: version.commit, random_battles: random.length, random_counted_to: MOST_USES },
    effects,
    exercised,
  ),
);
// Only the effects that a matching scenario runs: none of the others is verified.
const verifiedEffects = Object.fromEntries(
  Object.entries(verified.effects)
    .filter(([, entry]) => entry.scenarios.length > 0)
    .map(([effect, { random: _random, ...entry }]) => [effect, entry]),
);
writeFileSync(
  join(statusFolder, 'verified.json'),
  reportText({ showdown: version.commit, scenarios: [...matched] }, verifiedEffects, verified),
);

const all = Object.values(effects);
const tested = all.filter(e => e.scenarios.length > 0);
console.log(
  `${tested.length} of ${all.length} effects run in a scenario, and ${blocksIn(all)} blocks of code don't`,
);
console.log(
  `${blocksIn(Object.values(engine))} blocks of the battle engine don't run in a scenario`,
);
const outcomeCount = countOutcomes([
  exercised.outcomes,
  ...all.flatMap(e => (e.outcomes ? [e.outcomes] : [])),
]);
const verifiedCount = Object.values(verified.effects).filter(
  e =>
    e.subject_of?.length && blocksIn([e]) === 0 && countOutcomes([e.outcomes ?? {}]).missing === 0,
).length;
console.log(
  `${matched.size} scenarios match, which verify ${verifiedCount} effects and leave ` +
    `${blocksIn(Object.values(verified.engine))} blocks of the battle engine unverified`,
);
console.log(
  `${outcomeCount.seen} outcomes of rolls are seen, and ${outcomeCount.missing} are possible but not seen`,
);

const lost = Object.keys(before).filter(
  e => before[e]?.scenarios.length && effects[e]?.scenarios.length === 0,
);

if (lost.length > 0) {
  console.log(`no longer in any scenario: ${lost.join(', ')}`);
}
