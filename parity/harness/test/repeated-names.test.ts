// Tests finding names that a battle uses twice, in made-up steps: in two steps, within
// one step, and not at all.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { repeatedNames } from '../src/repeated-names.ts';
import type { Step } from '../src/scenario.ts';

const step = (names: string[], events: string[] = []): Pick<Step, 'named' | 'unnamed'> => ({
  named: Object.fromEntries(names.map(name => [name, { order: ['p1a', 'p2a'] }])),
  unnamed: events.map(event => ({ event, order: ['p1a', 'p2a'] })),
});

test('different names, and unnamed ties of the same kind, are fine', () => {
  const steps = [
    step(['t1:start:move-order'], ['Update', 'Update']),
    step(['t2:start:move-order']),
  ];
  assert.deepEqual(repeatedNames(steps), []);
});

test('a name used in two steps is found', () => {
  const steps = [step(['t1:start:move-order']), step([]), step(['t1:start:move-order'])];
  assert.deepEqual(repeatedNames(steps), ['t1:start:move-order is used twice, again in step 2']);
});

test('a name used twice in one step is found', () => {
  const steps = [step(['t1:start:move-order'], ['Update (t1:start:move-order again)'])];
  assert.deepEqual(repeatedNames(steps), [
    'a name is used twice in step 0: Update (t1:start:move-order again)',
  ]);
});
