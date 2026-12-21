// Writes recordings: what Showdown did when it played a scenario. `cargo xtask parity`
// runs it, with the Showdown builds there are as JSON.
//
// - `scenario` plays each scenario on the build for its patch, checks that it plays
//   back the same from its numbers, that no tie or random target has the same name as
//   another, and that the log has the text the scenario expects. A scenario without a
//   patch uses the newest build that has its regulation. One run can record many,
//   because starting Node and loading Showdown takes far longer than playing a battle.
//   If one fails, the rest are still recorded.
// - `find-seed` tries seeds until the log has that text, and writes the first one
//   into the scenario. Seeds whose battle goes too differently for the choices to fit
//   are skipped; any other error stops the search. If none works, it says what went
//   wrong with the last one.
// - `random` records numbered random battles into a folder. Several processes can
//   record them together, each doing one part, counted from 0.
//
// An error is printed with its stack but without Node's excerpt of the source, which
// makes a failed recording in CI easier to read.
//
// usage: node parity/harness/src/record.ts scenario <versions> (<scenario> <recording>)...
//        node parity/harness/src/record.ts find-seed <versions> <scenario>
//        node parity/harness/src/record.ts random <versions> <count> <folder> <part> <parts>
//
// <versions> is JSON: the Showdown builds there are, oldest first.

import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { randomScenario } from './random.ts';
import { record, replay } from './recorder.ts';
import { repeatedNames } from './repeated-names.ts';
import type { Recording, Scenario } from './scenario.ts';
import { formatOf, loadShowdown } from './showdown.ts';
import type { Showdown } from './showdown.ts';
import { RefusedChoice } from './refused-choice.ts';
import { UnplayableChoices } from './unplayable-choices.ts';

/** A build of Showdown, as `cargo xtask` describes it. */
interface Version {
  patch: string;
  commit: string;
  regulation: string;
  dir: string;
}

/** The build for a scenario's patch, or the newest one that has its regulation. */
function versionFor(versions: Version[], scenario: Scenario): Version {
  if (scenario.patch !== null) {
    const version = versions.find(v => v.patch === scenario.patch);

    if (!version) {
      throw new Error(`Showdown isn't built for patch ${scenario.patch}`);
    }

    return version;
  }

  const version = versions.findLast(v => {
    try {
      return formatOf(loadShowdown(v.dir), scenario.regulation);
    } catch {
      return false;
    }
  });

  if (!version) {
    throw new Error(`no build of Showdown has regulation ${scenario.regulation}`);
  }

  return version;
}

/** What a scenario expects to see but doesn't. */
function missing(scenario: Scenario, recording: Recording): string[] {
  const log = recording.steps.flatMap(step => step.log).join('\n');
  return scenario.expect.filter(text => !log.includes(text));
}

/** A recording with each step on its own line, so that changes can be read. */
function format({ steps, ...rest }: Recording): string {
  const { setup, winner, ...source } = rest;
  const fields = Object.entries({ ...source, winner, setup }).map(
    ([key, value]) => `${JSON.stringify(key)}: ${JSON.stringify(value)}`,
  );
  const lines = steps.map(step => `  ${JSON.stringify(step)}`).join(',\n');
  return `{\n${fields.join(',\n')},\n"steps": [\n${lines}\n]\n}\n`;
}

/** Records a battle, and makes sure that it plays back the same and uses no name twice. */
function recordAndCheck(
  showdown: Showdown,
  scenario: Scenario,
  source: { showdown: string; scenario: string },
) {
  const recording = record(showdown, scenario, source);
  const difference = replay(showdown, scenario, recording);

  if (difference) {
    throw new Error(`it doesn't play back the same: ${difference}`);
  }

  const repeated = repeatedNames(recording.steps);

  if (repeated.length > 0) {
    throw new Error(`the engine couldn't tell its answers apart: ${repeated.join('; ')}`);
  }

  return recording;
}

/** Reads a scenario, and finds the build to play it on. */
function open(versions: Version[], file: string) {
  const text = readFileSync(file, 'utf8');
  const scenario = JSON.parse(text) as Scenario;
  const version = versionFor(versions, scenario);
  const source = {
    showdown: version.commit,
    scenario: createHash('sha256').update(text).digest('hex'),
  };
  return { text, scenario, showdown: loadShowdown(version.dir), source };
}

/** Records a scenario into a file, if its log has what it expects. */
function recordInto(versions: Version[], file: string, output: string) {
  const { scenario, showdown, source } = open(versions, file);
  const recording = recordAndCheck(showdown, scenario, source);
  const absent = missing(scenario, recording);

  if (absent.length > 0) {
    throw new Error(
      `the log doesn't have ${absent.join(', ')}. Try \`cargo xtask parity find-seed\``,
    );
  }

  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, format(recording));
}

/**
 * The most seeds `find-seed` tries. No scenario has needed more than 19; past 1,000,
 * the scenario most likely asks for something its choices can't produce, and failing
 * sooner says so sooner.
 */
const MAX_SEEDS = 1000;

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const [command, versionsJson, ...args] = process.argv.slice(2);
const versions = JSON.parse(versionsJson ?? '[]') as Version[];

if (command === 'scenario') {
  if (args.length === 0 || args.length % 2 !== 0) {
    throw new Error('each scenario needs a file to write to');
  }

  for (let i = 0; i < args.length; i += 2) {
    const [file, output] = args.slice(i, i + 2) as [string, string];

    try {
      recordInto(versions, file, output);
    } catch (error) {
      console.error(`couldn't record ${file}: ${(error as Error).stack ?? String(error)}`);
      process.exitCode = 1;
    }
  }
} else if (command === 'find-seed') {
  const [file] = args as [string];
  const { text, scenario, showdown, source } = open(versions, file);
  let found: string | undefined;
  let problem = '';

  for (let n = 1; n <= MAX_SEEDS && !found; n += 1) {
    const seed = `sodium,${n.toString(16).padStart(32, '0')}`;

    try {
      const recording = record(showdown, { ...scenario, seed }, source);
      const absent = missing(scenario, recording);

      if (absent.length === 0) {
        found = seed;
      } else {
        problem = `the log doesn't have ${absent.join(', ')}`;
      }
    } catch (error) {
      // With other random results, the scenario's choices might not fit the battle.
      if (!(error instanceof RefusedChoice || error instanceof UnplayableChoices)) {
        throw error;
      }

      problem = error.message;
    }
  }

  if (!found) {
    throw new Error(`${file}: no seed gives what it expects. With the last one, ${problem}`);
  }

  // Only the seed field changes, so the rest of the file keeps its layout.
  const field = `"seed": ${JSON.stringify(scenario.seed)}`;

  if (text.split(field).length !== 2) {
    throw new Error(`${file}: can't find its seed field`);
  }

  writeFileSync(file, text.replace(field, `"seed": ${JSON.stringify(found)}`));
  console.log(`${file}: ${found}`);
} else if (command === 'random') {
  const [count, folder, part = '0', parts = '1'] = args as [string, string, string?, string?];
  const version = versions.at(-1);

  if (!version) {
    throw new Error('no build of Showdown');
  }

  const showdown = loadShowdown(version.dir);
  mkdirSync(folder, { recursive: true });

  for (let n = 1 + Number(part); n <= Number(count); n += Number(parts)) {
    const scenario = randomScenario(showdown, version.regulation, n);
    const recording = recordAndCheck(showdown, scenario, {
      showdown: version.commit,
      scenario: '',
    });
    const name = String(n).padStart(count.length, '0');
    writeFileSync(join(folder, `${name}.json`), JSON.stringify({ scenario, recording }));
  }
} else {
  throw new Error(`no such command: ${command}`);
}
