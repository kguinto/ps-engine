// Traces recordings for the parity viewer. `cargo xtask parity view` and `views` run
// it, with the Showdown builds there are as JSON, and read the traces it writes.
//
// Each recording is played on the build of the Showdown commit it was made with, so a
// recording from an older patch is traced on that patch's Showdown. A random battle's
// file holds both its scenario and its recording. One run can trace many, which saves
// starting Node and loading Showdown for each.
//
// usage: node parity/harness/src/view.ts scenario <versions> (<scenario> <recording> <trace>)...
//        node parity/harness/src/view.ts random <versions> (<battle> <trace>)...
//
// <versions> is JSON: the Showdown builds there are, oldest first.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { buildOf, readBuilds } from './builds.ts';
import type { Recording, Scenario } from './scenario.ts';
import { loadShowdown } from './showdown.ts';
import type { Showdown } from './showdown.ts';
import { trace } from './trace.ts';

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const readJson = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'));

const [command, versionsJson, ...args] = process.argv.slice(2);
const builds = readBuilds(versionsJson);
const loaded = new Map<string, Showdown>();

/** Traces one recording and writes the trace. */
function traceInto(scenario: Scenario, recording: Recording, output: string) {
  const { dir } = buildOf(builds, recording);
  const showdown = loaded.get(dir) ?? loadShowdown(dir);
  loaded.set(dir, showdown);
  const traced = trace(showdown, scenario, recording);
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, JSON.stringify(traced));
}

const size = { scenario: 3, random: 2 }[command ?? ''];

if (!size || args.length === 0 || args.length % size !== 0) {
  throw new Error(`no such command, or the wrong number of files: ${command}`);
}

for (let i = 0; i < args.length; i += size) {
  const [first, second, third] = args.slice(i, i + size) as [string, string, string?];

  try {
    if (command === 'scenario') {
      traceInto(readJson(first) as Scenario, readJson(second) as Recording, third as string);
    } else {
      const battle = readJson(first) as { scenario: Scenario; recording: Recording };
      traceInto(battle.scenario, battle.recording, second);
    }
  } catch (error) {
    throw new Error(`${first}: ${(error as Error).message}`, { cause: error });
  }
}
