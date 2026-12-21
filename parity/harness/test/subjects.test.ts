// Tests that effects get the scenarios about them, and that a wrong name is reported.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { withoutExcluded } from '../src/exclusions.ts';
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

test('a scenario that is not played on the newest Showdown cannot have a subject', () => {
  // Nothing says what ran in it, as for a scenario for an older patch.
  const { problems } = withSubjects(all, new Map([['turn/older', ['item:leftovers']]]));
  assert.equal(problems.length, 1);
  assert.ok(problems[0]?.includes('turn/older names item:leftovers'));
});

test('an excluded effect cannot be a subject', () => {
  const exclusions = [{ reason: 'a test', needs: [], effects: ['item:leftovers'], blocks: [] }];
  const { problems } = withSubjects(
    withoutExcluded(all, exclusions),
    new Map([['turn/a', ['item:leftovers']]]),
  );
  assert.equal(problems.length, 1);
  assert.ok(problems[0]?.includes("isn't an effect with code that counts"));
});
