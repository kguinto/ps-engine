// Tests recording choices that Showdown refuses before a step's own, with the refused-choice
// scenarios on the newest Showdown that's built.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { replay } from '../src/playback.ts';
import { record } from '../src/recorder.ts';
import type { OneSidedChoice, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

const source = { showdown: 'test', scenario: 'test' };

const scenario = (name: string) =>
  JSON.parse(
    readFileSync(join(import.meta.dirname, '../../scenarios', `${name}.json`), 'utf8'),
  ) as Scenario;

test('a refused choice is recorded with its kind, and the request afterwards', () => {
  const trapped = scenario('choice/switch-while-trapped-is-refused');
  const recording = record(showdown, trapped, source);
  const refused = recording.steps.flatMap(step => step.refused ?? []);
  assert.deepEqual(
    refused.map(({ side, choice, kind }) => [side, choice, kind]),
    [
      ['p1', 'move 1, switch 3', 'unavailable'],
      // Being trapped was shown by then, so trying again could never work.
      ['p1', 'switch 3, move 1', 'invalid'],
    ],
  );
  const [first] = refused;
  assert.match(first?.error ?? '', /trapped/);
  assert.ok(JSON.stringify(first?.request).includes('"trapped":true'));
  // Refusing changes nothing else, so the battle plays back the same.
  assert.equal(replay(showdown, trapped, recording), null);
});

test('a step with nothing refused has no list of refusals', () => {
  const recording = record(showdown, scenario('choice/switch-while-trapped-is-refused'), source);
  assert.equal(recording.steps[0]?.refused, undefined);
});

test('recording fails if Showdown accepts a choice the scenario says it refuses', () => {
  const legal = scenario('choice/choices-that-can-never-work-are-refused');
  const step = legal.choices[1] as Scenario['choices'][number];
  step.refused = [{ p1: 'move 1, move 1' }];
  assert.throws(() => record(showdown, legal, source), /Showdown accepted p1's "move 1, move 1"/);
  // Scenarios are read from JSON, so the types don't stop this.
  step.refused = [{ p1: 'move 7, move 1', p2: 'move 1, move 1' } as unknown as OneSidedChoice];
  assert.throws(() => record(showdown, legal, source), /each refused choice is one side's/);
});
