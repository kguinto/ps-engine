// Tests recording choices that Showdown refuses before a step's own, with the refused-choice
// scenarios on the newest Showdown that's built.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { replay } from '../src/playback.ts';
import { record, Session } from '../src/recorder.ts';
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

test('a choice after the battle is over is refused, in one last step with nothing else', () => {
  const over = scenario('choice/choices-after-the-battle-is-over-are-refused');
  const recording = record(showdown, over, source);
  const last = recording.steps.at(-1);
  assert.equal(recording.winner, 'Red');
  assert.deepEqual(
    last?.refused?.map(({ side, kind, error }) => [side, kind, error]),
    [
      ['p1', 'invalid', "Can't do anything: The game is over"],
      ['p2', 'invalid', "Can't do anything: The game is over"],
    ],
  );
  assert.deepEqual(last?.log, []);
  assert.equal(replay(showdown, over, recording), null);
  // Only one such step, and only with refused choices.
  const twice = structuredClone(over);
  twice.choices.push({ refused: [{ p1: 'move 1, move 1' }] });
  assert.throws(() => record(showdown, twice, source), /goes on after the battle is over/);
  const chosen = structuredClone(over);
  (chosen.choices.at(-1) as Scenario['choices'][number]).p1 = 'move 1, move 1';
  assert.throws(() => record(showdown, chosen, source), /goes on after the battle is over/);
});

test("a choice after its side's own is tried before the other side's", () => {
  const undo = scenario('choice/choosing-again-after-a-choice-that-cant-be-undone-is-refused');
  const recording = record(showdown, undo, source);
  const [refusal] = recording.steps.flatMap(step => step.refused ?? []);
  assert.equal(refusal?.after_own_choice, true);
  assert.equal(refusal?.kind, 'invalid');
  assert.match(refusal?.error ?? '', /Can't undo/);
  assert.equal(replay(showdown, undo, recording), null);
  // Before the side's own choice, the same choice is refused for another reason.
  const before = structuredClone(undo);
  const step = before.choices[2] as Scenario['choices'][number];
  step.refused = [{ p1: 'move 1' }];
  const [early] = record(showdown, before, source).steps.flatMap(s => s.refused ?? []);
  assert.doesNotMatch(early?.error ?? '', /Can't undo/);
  // The other side's choice has to come after it, or there's no decision left to refuse in.
  const session = new Session(showdown, undo);
  assert.throws(
    () => session.choose({ p1: 'team 1', refused: [{ p1: 'team 1', after_own_choice: true }] }),
    /only when both sides choose/,
  );
});

test('a choice refused with only a new request is its own kind', () => {
  const testfight = scenario(
    'choice/testfight-while-a-move-may-be-locked-is-refused-with-a-new-request',
  );
  const recording = record(showdown, testfight, source);
  const [refusal] = recording.steps.flatMap(step => step.refused ?? []);
  assert.equal(refusal?.kind, 'updated');
  assert.equal(refusal?.error, '');
  assert.ok(JSON.stringify(refusal?.request).includes('"update":true'));
  assert.equal(replay(showdown, testfight, recording), null);
});
