// Tests which effect a block of the battle engine's code is about, with lines like those in
// Showdown's build.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { effectBehind } from '../src/engine-effects.ts';

const listed = new Set([
  'ability:klutz',
  'item:utilityumbrella',
  'move:ingrain',
  'move:struggle',
  'condition:slp',
  'move:substitute',
]);
const behind = (before: string, code: string) =>
  effectBehind(`method() {\n    ${before} `, code, effect => listed.has(effect));

test('code that only runs once an effect is found is about that effect', () => {
  for (const [before, code, effect] of [
    ['if (this.hasItem("Utility Umbrella"))', 'return "";', 'item:utilityumbrella'],
    ['if (!ignore && this.hasAbility("klutz"))', '{ return true; }', 'ability:klutz'],
    ['if ("ingrain" in this.volatiles', '&& this.battle.gen >= 4', 'move:ingrain'],
    ['if (hit > 1 && pokemon.status === "slp"', '&& !usable', 'condition:slp'],
    ['if (a || move.id === "struggle"', '&& b', 'move:struggle'],
    ['if (f(a || b) && target.volatiles["substitute"])', 'return;', 'move:substitute'],
  ] as const) {
    assert.equal(behind(before, code), effect, before);
  }
});

test('code that something else can lead to, or that needs it gone, is not', () => {
  for (const [before, code] of [
    // The other half could be true instead.
    ['if (a || this.hasAbility("klutz"))', 'return true;'],
    ['if (this.hasAbility("klutz")', '|| a'],
    // It isn't there.
    ['if (!this.hasAbility("klutz"))', 'return true;'],
    ['if (!this.volatiles["substitute"]', '&& a'],
    ['if (move.id !== "struggle")', 'return;'],
    // Only something about it.
    ['if (this.volatiles["substitute"].hp <= 0)', 'return;'],
    // Two at once.
    ['if (this.hasAbility("klutz") && this.volatiles["ingrain"])', 'return;'],
    // Not one that's counted.
    ['if (this.volatiles["dynamax"])', 'return;'],
    // The check is over, or on another line.
    ['if (this.hasAbility("klutz")) a();', 'else b();'],
    ['if (this.hasAbility("klutz")) {\n      ', 'b();'],
    ['const x = this.hasAbility("klutz")', '? 1'],
  ] as const) {
    assert.equal(behind(before, code), null, before);
  }
});
