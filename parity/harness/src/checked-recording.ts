// Records a scenario and makes sure the recording can be used: it plays back the same from
// its numbers, and no tie or random target has the same name as another. Also says what the
// log lacks of what the scenario expects, and lays a recording out as the text of its file.
//
// Everything that writes a scenario's recording does it through here: record.ts, and
// make-legal.ts for a scenario it has rewritten.

import { replay } from './playback.ts';
import { record } from './recorder.ts';
import { repeatedNames } from './repeated-names.ts';
import type { Recording, Scenario } from './scenario.ts';
import type { Showdown } from './showdown.ts';

/** What a scenario expects to see but doesn't. */
export function missing(scenario: Scenario, recording: Recording): string[] {
  const log = recording.steps.flatMap(step => step.log).join('\n');
  return scenario.expect.filter(text => !log.includes(text));
}

/** A recording with each step on its own line, so that changes can be read. */
export function recordingText({ steps, ...rest }: Recording): string {
  const { setup, winner, ...source } = rest;
  const fields = Object.entries({ ...source, winner, setup }).map(
    ([key, value]) => `${JSON.stringify(key)}: ${JSON.stringify(value)}`,
  );
  const lines = steps.map(step => `  ${JSON.stringify(step)}`).join(',\n');
  return `{\n${fields.join(',\n')},\n"steps": [\n${lines}\n]\n}\n`;
}

/** Records a battle, and makes sure that it plays back the same and uses no name twice. */
export function recordAndCheck(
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
