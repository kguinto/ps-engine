// Tests counting effects that Showdown asks about one event together, on recorded scenarios
// played on the newest Showdown that's built.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { watchPairs } from '../src/pairs.ts';
import { replay } from '../src/recorder.ts';
import type { Recording, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

/** The pairs in a scenario, as "first + second: event". */
function pairsIn(name: string): Set<string> {
  const read = (folder: string): unknown =>
    JSON.parse(readFileSync(join(import.meta.dirname, '../..', folder, `${name}.json`), 'utf8'));
  const found = new Set<string>();
  const difference = replay(
    showdown,
    read('scenarios') as Scenario,
    read('recordings') as Recording,
    battle => watchPairs(battle, ([a, b], event) => found.add(`${a} + ${b}: ${event}`)),
  );
  assert.equal(difference, null);
  return found;
}

test('effects asked about the same event together are a pair, named as coverage names them', () => {
  const pairs = pairsIn('move/aurora-veil-does-not-add-to-screens');
  assert.ok(pairs.has('move:lightscreen + move:reflect: ModifyDamage'), [...pairs].join('\n'));

  // In order, and never an effect with itself.
  for (const pair of pairs) {
    const [, first = '', second = ''] = /^(\S+) \+ (\S+):/.exec(pair) ?? [];
    assert.ok(first < second, pair);
  }
});

test('the format’s rules don’t count', () => {
  const pairs = [...pairsIn('ability/shell-armor-blocks-critical-hits')];
  assert.ok(!pairs.some(pair => /\b(format|rule|ruleset):/.test(pair)), pairs.join('\n'));
});
