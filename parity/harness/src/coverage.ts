// Writes `parity/exercised.json`: which code of effects, and of Showdown's battle engine,
// the scenarios run, and which blocks of it they never reach. `cargo xtask parity coverage`
// runs it, and so does recording everything.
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
//          <random folder> <exclusions> <effect list>
//
// <versions> is JSON: the Showdown builds there are, oldest first. <game data> is
// ps-data's `data` folder. <effect list> is the file the engine's list goes in. <exclusions> is JSON too: what's in
// `parity/coverage-excluded.toml`, which is left out. It fails if any of that has run,
// or needs something that Showdown has never had.

import { existsSync, globSync, readFileSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { join } from 'node:path';
import { Worker } from 'node:worker_threads';

import { newestBuild, readBuilds } from './builds.ts';
import { addRan } from './code-blocks.ts';
import type { Ran } from './code-blocks.ts';
import { writeEffectList } from './effect-list.ts';
import { MOST_USES, reportEffects } from './effect-report.ts';
import { ENGINE } from './engine-code.ts';
import { countTowardsEffects } from './engine-effects.ts';
import type { EffectReport } from './effect-report.ts';
import {
  exclusionProblems,
  outcomeExclusionProblems,
  unknownNeeds,
  withoutExcluded,
} from './exclusions.ts';
import type { Exclusion } from './exclusions.ts';
import type { Battle, Job, Measured, Uses } from './measure.ts';
import { addTallies, countOutcomes, reportOutcomes } from './outcome-report.ts';
import type { OutcomesReport, Tallies } from './outcome-report.ts';
import { ENGINE as ENGINE_ROLLS } from './outcomes.ts';
import type { Recording, Scenario } from './scenario.ts';
import { loadShowdown } from './showdown.ts';
import { withSubjects } from './subjects.ts';

interface Report {
  showdown: string;
  random_battles: number;
  /** Where counting an effect's random battles stops. */
  random_counted_to: number;
  effects: Record<string, EffectReport>;
  /** Showdown's battle engine, by class, such as `pokemon`. */
  engine: Record<string, EngineReport>;
  /** The outcomes of the battle engine's own rolls. */
  outcomes: OutcomesReport;
}

/** How one of the battle engine's classes did. Which scenarios ran it isn't kept: they all do. */
interface EngineReport extends Pick<EffectReport, 'not_run' | 'missed'> {
  /** How many methods it has, excluded ones too. */
  methods: number;
}

/** A thread takes about a second to load Showdown, so more than this gains little. */
const MOST_THREADS = 8;

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const [versionsJson, gameData, parity, randomFolder, exclusions, effectList] =
  process.argv.slice(2);

if (!versionsJson || !gameData || !parity || !randomFolder || !exclusions || !effectList) {
  throw new Error(
    'usage: coverage.ts <versions> <game data> <parity> <random> <exclusions> <effect list>',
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
const scenarios = everyScenario.filter(({ recording }) => {
  const { showdown } = JSON.parse(readFileSync(recording, 'utf8')) as Recording;
  return showdown === version.commit;
});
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
const uses = new Map<string, Uses>();
const tallies: Tallies = new Map();

for (const result of results) {
  addRan(ran, result.ran);
  addRan(ranInScenarios, result.ranInScenarios);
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
const excluded = JSON.parse(exclusions) as Exclusion[];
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
const { effects: inScenarios, problems: wrongSubjects } = withSubjects(
  withoutExcluded(
    reportEffects({ callbacks, withoutCode, generation, uses, ran: ranInScenarios }),
    excluded,
  ),
  subjects,
);

if (wrongSubjects.length > 0) {
  throw new Error(`some scenarios have the wrong subjects:\n${wrongSubjects.join('\n')}`);
}

const outcomeReports = reportOutcomes(
  tallies,
  excluded.flatMap(e => e.outcomes ?? []),
);
const excludedEffects = new Set(excluded.flatMap(e => e.effects));

for (const [effect, outcomes] of outcomeReports) {
  const entry = inScenarios[effect];

  if (entry) {
    entry.outcomes = outcomes;
  } else if (effect !== ENGINE_ROLLS && !excludedEffects.has(effect)) {
    throw new Error(`${effect} rolls, but has no entry`);
  }
}

const engineOutcomes = outcomeReports.get(ENGINE_ROLLS) ?? {};
const damageMissing = engineOutcomes.damage?.missing;

// Random battles count towards it, and draw thousands, so this means they aren't sampling it.
if (damageMissing) {
  throw new Error(`the damage roll never gave ${damageMissing.join(', ')}, even in random battles`);
}

const engineReports = countTowardsEffects(
  reportEffects({ callbacks: methods, generation, uses, ran: ranInScenarios }),
  inScenarios,
  excluded,
  { engine: methods, generation, ran: ranInScenarios },
);
// What's excluded among the battle engine's blocks that have just been moved to an effect.
const effects = withoutExcluded(inScenarios, excluded);
const engine: Report['engine'] = Object.fromEntries(
  Object.entries(engineReports).map(([name, { not_run, missed }]) => [
    name.slice(ENGINE.length),
    {
      methods: methods.filter(m => m.effect === name).length,
      ...(not_run && { not_run }),
      ...(missed && { missed }),
    },
  ]),
);

writeEffectList(effectList, callbacks, handledElsewhere);

const output = join(parity, 'exercised.json');
const before = existsSync(output)
  ? (JSON.parse(readFileSync(output, 'utf8')) as Report).effects
  : {};
// One effect on each line, so that changes can be read.
const lines = Object.entries(effects).map(
  ([effect, entry]) => `  ${JSON.stringify(effect)}: ${JSON.stringify(entry)}`,
);
// The battle engine's methods are long, so each block of code has its own line.
const engineText = JSON.stringify(engine, null, 1);
const outcomeLines = Object.entries(engineOutcomes).map(
  ([question, report]) => `  ${JSON.stringify(question)}: ${JSON.stringify(report)}`,
);
writeFileSync(
  output,
  `{\n"showdown": ${JSON.stringify(version.commit)},\n"random_battles": ${random.length},\n` +
    `"random_counted_to": ${MOST_USES},\n"effects": {\n${lines.join(',\n')}\n},\n"engine": ${engineText},\n` +
    `"outcomes": {\n${outcomeLines.join(',\n')}\n}\n}\n`,
);

const all = Object.values(effects);
const tested = all.filter(e => e.scenarios.length > 0);
const blocksIn = (reports: Pick<EffectReport, 'not_run' | 'missed'>[]) =>
  reports
    .map(e => (e.not_run?.length ?? 0) + Object.values(e.missed ?? {}).flat().length)
    .reduce((a, b) => a + b, 0);
console.log(
  `${tested.length} of ${all.length} effects run in a scenario, and ${blocksIn(all)} blocks of code don't`,
);
console.log(
  `${blocksIn(Object.values(engine))} blocks of the battle engine don't run in a scenario`,
);
const outcomeCount = countOutcomes([
  engineOutcomes,
  ...all.flatMap(e => (e.outcomes ? [e.outcomes] : [])),
]);
console.log(
  `${outcomeCount.seen} outcomes of rolls are seen, and ${outcomeCount.missing} are possible but not seen`,
);

const lost = Object.keys(before).filter(
  e => before[e]?.scenarios.length && effects[e]?.scenarios.length === 0,
);

if (lost.length > 0) {
  console.log(`no longer in any scenario: ${lost.join(', ')}`);
}
