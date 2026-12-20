// Traces a recording for the parity viewer. `cargo xtask parity view` runs it, with
// the Showdown builds there are as JSON, and reads the trace it writes.
//
// The recording is played on the build of the Showdown commit it was made with, so a
// recording from an older patch is traced on that patch's Showdown. A random battle's
// file holds both its scenario and its recording.
//
// usage: node parity/harness/src/view.ts scenario <versions> <scenario> <recording> <trace>
//        node parity/harness/src/view.ts random <versions> <battle> <trace>
//
// <versions> is JSON: the Showdown builds there are, oldest first.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import type { Recording, Scenario } from './scenario.ts';
import { loadShowdown } from './showdown.ts';
import { trace } from './trace.ts';

/** A build of Showdown, as `cargo xtask` describes it. */
interface Version {
  patch: string;
  commit: string;
  dir: string;
}

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const readJson = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'));

const [command, versionsJson, ...args] = process.argv.slice(2);
const versions = JSON.parse(versionsJson ?? '[]') as Version[];
let scenario: Scenario;
let recording: Recording;
let output: string | undefined;

if (command === 'scenario') {
  const [scenarioFile, recordingFile] = args as [string, string];
  scenario = readJson(scenarioFile) as Scenario;
  recording = readJson(recordingFile) as Recording;
  [, , output] = args;
} else if (command === 'random') {
  const [file] = args as [string];
  ({ scenario, recording } = readJson(file) as { scenario: Scenario; recording: Recording });
  [, output] = args;
} else {
  throw new Error(`no such command: ${command}`);
}

const version = versions.find(v => v.commit === recording.showdown);

if (!version) {
  throw new Error(
    `it was recorded on Showdown ${recording.showdown.slice(0, 7)}, which isn't built. ` +
      'Run `cargo xtask showdown fetch all`',
  );
}

if (!output) {
  throw new Error('no file to write to');
}

const traced = trace(loadShowdown(version.dir), scenario, recording);
mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, JSON.stringify(traced));
