// Writes `parity/exercised.json`: which effects' code the recorded battles run on
// Showdown, and which blocks of it they never reach. `cargo xtask parity coverage` runs
// it, and so does recording everything.
//
// It says what the battles exercise, not whether the engine gets it right. Only
// Showdown is involved: if no battle reaches some code, matching every battle says
// nothing about it.
//
// The battles are the scenarios and the random ones, on the newest version of Showdown.
// A scenario recorded on an older one isn't counted. They're shared between threads, and
// the result doesn't depend on how many there are.
//
// It then prints totals, and the effects that no longer run in any scenario, or in any
// battle, compared with the file it replaces.
//
// usage: node parity/harness/src/coverage.ts <versions> <game data> <parity folder>
//          <random folder> <exclusions>
//
// <versions> is JSON: the Showdown builds there are, oldest first. <game data> is
// ps-data's `data` folder. <exclusions> is JSON too: what's in
// `parity/coverage-excluded.toml`, which is left out. It fails if any of that has run.

import { existsSync, globSync, readFileSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { join } from 'node:path';
import { Worker } from 'node:worker_threads';

import { addRan } from './code-blocks.ts';
import type { Ran } from './code-blocks.ts';
import { reportEffects } from './effect-report.ts';
import type { EffectReport } from './effect-report.ts';
import { exclude } from './exclusions.ts';
import type { Exclusion } from './exclusions.ts';
import type { Battle, Job, Measured, Uses } from './measure.ts';
import type { Recording } from './scenario.ts';

interface Report {
  showdown: string;
  random_battles: number;
  effects: Record<string, EffectReport>;
}

/** A thread takes about a second to load Showdown, so more than this gains little. */
const MOST_THREADS = 8;

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const [versionsJson, gameData, parity, randomFolder, exclusions] = process.argv.slice(2);

if (!versionsJson || !gameData || !parity || !randomFolder || !exclusions) {
  throw new Error('usage: coverage.ts <versions> <game data> <parity> <random> <exclusions>');
}

const version = (JSON.parse(versionsJson) as { commit: string; dir: string }[]).at(-1);

if (!version) {
  throw new Error('no build of Showdown');
}

const run = (job: Job) =>
  new Promise<Measured>((resolve, reject) => {
    const worker = new Worker(new URL('measure.ts', import.meta.url), { workerData: job });
    worker.once('message', resolve);
    worker.once('error', reject);
  });

const scenarios: Battle[] = globSync('scenarios/**/*.json', { cwd: parity })
  .toSorted()
  .map(file => ({
    name: file.replace(/^scenarios.(.*)\.json$/, '$1').replaceAll('\\', '/'),
    scenario: join(parity, file),
    recording: join(parity, file.replace(/^scenarios/, 'recordings')),
  }))
  .filter(({ recording }) => {
    const { showdown } = JSON.parse(readFileSync(recording, 'utf8')) as Recording;
    return showdown === version.commit;
  });
const random: Battle[] = globSync('*.json', { cwd: randomFolder })
  .toSorted()
  .map(file => ({ random: join(randomFolder, file) }));
const battles = [...scenarios, ...random];
const threads = Math.min(availableParallelism(), MOST_THREADS);
const results = await Promise.all(
  Array.from({ length: threads }, (_, part) =>
    run({
      showdown: version.dir,
      gameData,
      battles: battles.filter((_battle, i) => i % threads === part),
    }),
  ),
);

const ran: Ran = new Map();
const uses = new Map<string, Uses>();

for (const result of results) {
  addRan(ran, result.ran);

  for (const [effect, more] of result.uses) {
    const { scenarios: s, random: r } = uses.get(effect) ?? { scenarios: [], random: 0 };
    uses.set(effect, { scenarios: [...s, ...more.scenarios], random: r + more.random });
  }
}

const { callbacks, generation } = results[0] as Measured;
const { effects, problems } = exclude(
  reportEffects({ callbacks, generation, uses, ran }),
  JSON.parse(exclusions) as Exclusion[],
);

if (problems.length > 0) {
  throw new Error(`parity/coverage-excluded.toml is wrong:\n${problems.join('\n')}`);
}

const output = join(parity, 'exercised.json');
const before = existsSync(output)
  ? (JSON.parse(readFileSync(output, 'utf8')) as Report).effects
  : {};
// One effect on each line, so that changes can be read.
const lines = Object.entries(effects).map(
  ([effect, entry]) => `  ${JSON.stringify(effect)}: ${JSON.stringify(entry)}`,
);
writeFileSync(
  output,
  `{\n"showdown": ${JSON.stringify(version.commit)},\n"random_battles": ${random.length},\n` +
    `"effects": {\n${lines.join(',\n')}\n}\n}\n`,
);

const all = Object.values(effects);
const exercised = all.filter(e => e.scenarios.length + e.random > 0);
const blocks = all
  .map(e => (e.not_run?.length ?? 0) + Object.values(e.missed ?? {}).flat().length)
  .reduce((a, b) => a + b, 0);
console.log(
  `${exercised.length} of ${all.length} effects ran, and ${blocks} blocks of code didn't`,
);

const ranIn = (entry: Uses, kind: keyof Uses) =>
  kind === 'random' ? entry.random > 0 : entry.scenarios.length > 0;
const lost = (kind: keyof Uses) =>
  Object.entries(before)
    .filter(([e, was]) => ranIn(was, kind) && effects[e] && !ranIn(effects[e], kind))
    .map(([e]) => e);

for (const [kind, where] of [
  ['scenarios', 'any scenario'],
  ['random', 'any random battle'],
] as const) {
  if (lost(kind).length > 0) {
    console.log(`no longer in ${where}: ${lost(kind).join(', ')}`);
  }
}
