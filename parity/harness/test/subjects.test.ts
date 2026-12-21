// Tests that effects get the scenarios about them, and that a wrong name is reported.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { withSubjects } from '../src/subjects.ts';

const all = {
  'item:leftovers': { scenarios: ['turn/a', 'turn/b'], random: 0 },
  'ability:immunity': { scenarios: ['turn/a', 'turn/b'], random: 3 },
};

test('an effect has the scenarios that name it, not every one it runs in', () => {
  const { effects, problems } = withSubjects(
    all,
    new Map([
      ['turn/b', ['item:leftovers']],
      ['turn/a', ['item:leftovers', 'item:leftovers']],
      ['turn/c', []],
    ]),
  );
  assert.deepEqual(problems, []);
  assert.deepEqual(effects['item:leftovers']?.subject_of, ['turn/a', 'turn/b']);
  assert.deepEqual(effects['ability:immunity'], all['ability:immunity']);
});

test('a name that is unknown, or does not run in the scenario, is reported', () => {
  const { problems } = withSubjects(
    all,
    new Map([['turn/c', ['item:leftovers', 'item:leftover']]]),
  );
  assert.equal(problems.length, 2);
  assert.ok(problems.some(p => p.includes("item:leftovers, which doesn't run in it")));
  assert.ok(problems.some(p => p.includes("item:leftover, which isn't an effect")));
});
