// Tests that excluded code is left out, and that a wrong exclusion is reported.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { exclude } from '../src/exclusions.ts';

const effects = () => ({
  'ability:unused': { scenarios: 0, random: 0, not_run: ['onStart'] },
  'move:used': { scenarios: 1, random: 0, missed: { onHit: ['return;', 'return; (2)'] } },
});

const block = (code: string) => ({ effect: 'move:used', callback: 'onHit', code });

test('excluded effects and blocks are left out', () => {
  const left = effects();
  const reason = 'a test';
  assert.deepEqual(
    exclude(left, [
      { reason, effects: ['ability:unused'], blocks: [] },
      { reason, effects: [], blocks: [block('return;')] },
    ]),
    [],
  );
  assert.deepEqual(left, {
    'move:used': { scenarios: 1, random: 0, missed: { onHit: ['return; (2)'] } },
  });
  // With nothing left, the parts that would be empty go too.
  exclude(left, [{ reason, effects: [], blocks: [block('return; (2)')] }]);
  assert.deepEqual(left, { 'move:used': { scenarios: 1, random: 0 } });
});

test('an exclusion that has run, or is gone, is reported', () => {
  const problems = exclude(effects(), [
    { reason: 'a test', effects: ['move:used', 'item:gone'], blocks: [block('throw;')] },
  ]);
  assert.equal(problems.length, 3);
  assert.ok(problems.some(p => p.includes('move:used has run')));
  assert.ok(problems.some(p => p.includes("there's no item:gone")));
  assert.ok(problems.some(p => p.includes('throw;')));
});
