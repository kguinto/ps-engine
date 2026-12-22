// Tests playing a recording again, on the newest Showdown that's built.
//
// A random battle checks that a recording plays back the same, and that a changed log
// line, tie or number, a number left unused, or one missing, is noticed. It also checks
// that playing again makes the recorder's checks on choices and the battle's end:
// trace.test.ts checks the same through tracing.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { difference, replay } from '../src/playback.ts';
import { randomScenario } from '../src/random.ts';
import { record } from '../src/recorder.ts';
import type { Recording, Step } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

const source = { showdown: 'test', scenario: 'test' };

const alter = (recording: Recording, change: (copy: Recording) => void) => {
  const copy = structuredClone(recording);
  change(copy);
  return copy;
};

test('a recording plays again from its numbers, and any change is noticed', () => {
  const scenario = randomScenario(showdown, 'M-D', 1);
  const recording = record(showdown, scenario, source);
  assert.notEqual(recording.winner, null);
  assert.equal(replay(showdown, scenario, recording), null);

  const last = recording.steps.length - 1;
  const log = alter(recording, r => r.steps[last]?.log.splice(0, 1, '|-crit|p1a: Nobody'));
  assert.match(replay(showdown, scenario, log) ?? '', new RegExp(`^/steps/${last}/log/0: `));
  const name = recording.steps.findIndex(s => Object.keys(s.named).length > 0);
  const ties = structuredClone(recording);
  const tied = ties.steps[name];
  assert.ok(tied);
  tied.named = {};
  assert.match(replay(showdown, scenario, ties) ?? '', new RegExp(`^/steps/${name}/named/`));
  const extra = alter(recording, r => r.steps[last]?.numbers.push(1));
  assert.match(replay(showdown, scenario, extra) ?? '', new RegExp(`^/steps/${last}/numbers/`));
  const after = alter(recording, r => r.steps.push({ ...(r.steps[last] as Step), numbers: [1] }));
  assert.equal(replay(showdown, scenario, after), 'not every recorded number was used');
  const missing = alter(recording, r => r.steps[last]?.numbers.pop());
  assert.throws(() => replay(showdown, scenario, missing), /ran out of recorded numbers/);
});

test("playing again checks the scenario's choices and the battle's end", () => {
  const scenario = randomScenario(showdown, 'M-D', 1);
  const recording = record(showdown, scenario, source);
  const after = { ...scenario, choices: [...scenario.choices, { p1: 'move 1', p2: 'move 1' }] };
  assert.throws(() => replay(showdown, after, recording), /goes on after the battle is over/);
  const oneSided = structuredClone(scenario);
  delete oneSided.choices[0]?.p2;
  assert.throws(() => replay(showdown, oneSided, recording), /step 1 asks p1 and p2, not p1/);
});

test('a difference is found by its path', () => {
  assert.equal(difference({ a: [1, 2] }, { a: [1, 2] }), null);
  assert.equal(difference({ a: [1, 2] }, { a: [1, 3] }), '/a/1: 2 became 3');
  assert.equal(difference({ a: 1 }, {}), '/a: 1 became undefined');
});
