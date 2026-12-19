// Writes recordings. Run it with `cargo xtask parity record`.
//
// usage: node harness/src/record.ts scenario <versions> <scenario> <recording>
//        node harness/src/record.ts find-seed <versions> <scenario>
//        node harness/src/record.ts random <versions> <count> <folder> <part> <parts>
//
// <versions> is JSON: the Showdown builds there are, oldest first. Several processes can
// record the random battles together, each doing one part, from 0.

import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { randomScenario } from './random.ts';
import { record, replay } from './recorder.ts';
import type { Recording, Scenario } from './scenario.ts';
import { formatOf, loadShowdown } from './showdown.ts';
import type { Showdown } from './showdown.ts';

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
    if (!version) throw new Error(`Showdown isn't built for patch ${scenario.patch}`);
    return version;
  }
  const version = versions.findLast(v => {
    try {
      return formatOf(loadShowdown(v.dir), scenario.regulation);
    } catch {
      return false;
    }
  });
  if (!version) throw new Error(`no build of Showdown has regulation ${scenario.regulation}`);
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

/** Records a battle, and makes sure that it plays back the same. */
function recordAndCheck(showdown: Showdown, scenario: Scenario, source: { showdown: string; scenario: string }) {
  const recording = record(showdown, scenario, source);
  const difference = replay(showdown, scenario, recording);
  if (difference) throw new Error(`it doesn't play back the same: ${difference}`);
  return recording;
}

const [command, versionsJson, ...args] = process.argv.slice(2);
const versions = JSON.parse(versionsJson ?? '[]') as Version[];

process.on('uncaughtException', error => {
  console.error(error.message);
  process.exitCode = 1;
});

if (command === 'scenario' || command === 'find-seed') {
  const [file, output] = args as [string, string | undefined];
  const text = readFileSync(file, 'utf8');
  const scenario = JSON.parse(text) as Scenario;
  const version = versionFor(versions, scenario);
  const showdown = loadShowdown(version.dir);
  const source = {
    showdown: version.commit,
    scenario: createHash('sha256').update(text).digest('hex'),
  };
  if (command === 'scenario') {
    const recording = recordAndCheck(showdown, scenario, source);
    const absent = missing(scenario, recording);
    if (absent.length > 0) {
      throw new Error(`${file}: the log doesn't have ${absent.join(', ')}. Try \`cargo xtask parity find-seed\``);
    }
    if (!output) throw new Error('no file to write to');
    mkdirSync(dirname(output), { recursive: true });
    writeFileSync(output, format(recording));
  } else {
    let found: string | undefined;
    let problem = '';
    for (let n = 1; n <= 1000 && !found; n++) {
      const seed = `sodium,${n.toString(16).padStart(32, '0')}`;
      try {
        const absent = missing(scenario, record(showdown, { ...scenario, seed }, source));
        if (absent.length === 0) found = seed;
        else problem = `the log doesn't have ${absent.join(', ')}`;
      } catch (error) {
        // With other random results, the scenario's choices might not be possible.
        problem = error instanceof Error ? error.message : String(error);
      }
    }
    if (!found) throw new Error(`${file}: no seed gives what it expects. With the last one, ${problem}`);
    writeFileSync(file, text.replace(JSON.stringify(scenario.seed), JSON.stringify(found)));
    console.log(`${file}: ${found}`);
  }
} else if (command === 'random') {
  const [count, folder, part, parts] = args as [string, string, string, string];
  const version = versions.at(-1);
  if (!version) throw new Error('no build of Showdown');
  const showdown = loadShowdown(version.dir);
  mkdirSync(folder, { recursive: true });
  for (let n = 1 + Number(part); n <= Number(count); n += Number(parts)) {
    const scenario = randomScenario(showdown, version.regulation, n);
    const recording = recordAndCheck(showdown, scenario, { showdown: version.commit, scenario: '' });
    const name = String(n).padStart(String(count).length, '0');
    writeFileSync(join(folder, `${name}.json`), JSON.stringify({ scenario, recording }));
  }
} else {
  throw new Error(`no such command: ${command}`);
}
