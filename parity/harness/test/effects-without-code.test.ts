// Tests noticing when an effect with no function of its own matters, by playing recorded
// scenarios on the newest Showdown that's built: one Showdown asks about by name, and one
// that's only a fixed value.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { effectsWithoutCode, watchUses } from '../src/effects-without-code.ts';
import { replay } from '../src/recorder.ts';
import type { Recording, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

/** Which of these effects matter in a scenario. */
function usedIn(name: string, effects: string[]): string[] {
  const read = (folder: string): unknown =>
    JSON.parse(readFileSync(join(import.meta.dirname, '../..', folder, `${name}.json`), 'utf8'));
  const used = new Set<string>();
  const difference = replay(
    showdown,
    read('scenarios') as Scenario,
    read('recordings') as Recording,
    battle => watchUses(battle, showdown, new Set(effects), effect => used.add(effect)),
  );
  assert.equal(difference, null);
  return [...used];
}

const effects = ['ability:honeygather', 'ability:shellarmor', 'item:lightclay'];

test('an item that another effect asks about counts when its holder has it', () => {
  assert.deepEqual(usedIn('move/reflect-light-clay-lasts-longer', effects), ['item:lightclay']);
});

test('an ability that is only a fixed value counts when it is used', () => {
  // Snorlax has Honey Gather there, which does nothing.
  assert.deepEqual(usedIn('ability/shell-armor-blocks-critical-hits', effects), [
    'ability:shellarmor',
  ]);
});

test('only effects with no function are listed', () => {
  const callbacks = [{ effect: 'ability:drizzle', name: 'onStart', run: () => null }];
  assert.deepEqual(
    [...effectsWithoutCode(['ability:drizzle', 'ability:levitate'], callbacks)],
    ['ability:levitate'],
  );
});
