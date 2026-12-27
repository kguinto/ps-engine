// Tests the answers that handler-rolls.ts works out by hand from Showdown's code, rather than
// taking them from the call: Moody's two questions, Effect Spore's result and Forewarn's pick. Few
// scenarios reach their edges, so they're checked here directly.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { forewarnPick, moody, sporeResult } from '../src/handler-rolls.ts';
import type { Pokemon } from '../src/showdown.ts';

/** What Moody asks for its `drawn`th number, with these boosts. */
const moodyAsks = (drawn: number, boosts: Record<string, number>) =>
  moody.ask({ event: 'Residual', holder: { boosts }, drawn });

test('Moody raises a stat, then lowers one', () => {
  assert.equal(moodyAsks(0, { atk: 6 }), 'raises');
  assert.equal(moodyAsks(1, { atk: 6 }), 'lowers');
});

test('Moody only lowers when every stat is at +6', () => {
  const maxed = { atk: 6, def: 6, spa: 6, spd: 6, spe: 6 };
  assert.equal(moodyAsks(0, maxed), 'lowers');
});

test("Effect Spore's result goes by `random(100)`", () => {
  const results = [0, 10, 11, 20, 21, 29, 30, 99].map(sporeResult);
  assert.deepEqual(results, ['slp', 'slp', 'par', 'par', 'psn', 'psn', 'nothing', 'nothing']);
});

/** A foe in this slot, as Forewarn's pick needs one. */
const foe = (slot: string) => ({ getSlot: () => slot }) as unknown as Pokemon;

test("Forewarn's pick names the foe, so two foes with the same move differ", () => {
  const closeCombat = { id: 'closecombat' };
  assert.equal(forewarnPick([closeCombat, foe('p2a')]), 'closecombat:a');
  assert.equal(forewarnPick([closeCombat, foe('p2b')]), 'closecombat:b');
});
