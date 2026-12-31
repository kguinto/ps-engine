// Tests noticing when an effect with no function of its own matters, by playing recorded
// scenarios on the newest Showdown that's built: one Showdown asks about by name, one that's
// only a fixed value, and a move used through another. Also tests telling them apart from
// those that do nothing without playing a battle, for the engine's list of effects that have
// code.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { effectsWithoutCode, handledElsewhere, watchUses } from '../src/effects-without-code.ts';
import { engineCallbacks } from '../src/engine-code.ts';
import { replay } from '../src/playback.ts';
import type { Recording, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

/** Each time one of these effects matters in a scenario, in order. */
function usesIn(name: string, effects: string[]): string[] {
  const read = (folder: string): unknown =>
    JSON.parse(readFileSync(join(import.meta.dirname, '../..', folder, `${name}.json`), 'utf8'));
  const used: string[] = [];
  const difference = replay(
    showdown,
    read('scenarios') as Scenario,
    read('recordings') as Recording,
    battle => watchUses(battle, showdown, new Set(effects), effect => used.push(effect)),
  );
  assert.equal(difference, null);
  return used;
}

/** Which of these effects matter in a scenario. */
const usedIn = (name: string, effects: string[]) => [...new Set(usesIn(name, effects))];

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

test('a move with no function counts when it is used, even through another move', () => {
  // Jolteon uses Thunderbolt, and then Lopunny's Copycat does. Then both Snorlax use Amnesia.
  assert.deepEqual(usesIn('move/copycat-uses-last-move', ['move:amnesia', 'move:thunderbolt']), [
    'move:thunderbolt',
    'move:thunderbolt',
    'move:amnesia',
    'move:amnesia',
  ]);
});

test('only effects with no function are listed', () => {
  const callbacks = [{ effect: 'ability:drizzle', name: 'onStart', run: () => null }];
  assert.deepEqual(
    [...effectsWithoutCode(['ability:drizzle', 'ability:levitate'], callbacks)],
    ['ability:levitate'],
  );
});

test('an effect counts as handled elsewhere if code names it or it has a fixed value', () => {
  // `Pokemon.isGrounded` names Levitate. Battle Armor has `onCriticalHit: false`.
  const functions = engineCallbacks(showdown, 'M-D').filter(({ name }) => name === 'isGrounded');
  assert.equal(functions.length, 1);
  assert.deepEqual(
    handledElsewhere(
      ['ability:battlearmor', 'ability:honeygather', 'ability:levitate', 'move:thunderbolt'],
      functions,
      showdown.Dex.mod('champions'),
    ),
    ['ability:battlearmor', 'ability:levitate'],
  );
});
