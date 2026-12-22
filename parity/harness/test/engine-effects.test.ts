// Tests which effect a block of the battle engine's code is about, with lines like those in
// Showdown's build, and how exclusions decide which blocks move and where they're checked.

import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';

import { reportEffects } from '../src/effect-report.ts';
import type { EffectReport } from '../src/effect-report.ts';
import { countTowardsEffects, creditEffects, effectBehind } from '../src/engine-effects.ts';
import { exclusionProblems, withoutExcluded } from '../src/exclusions.ts';
import type { Exclusion } from '../src/exclusions.ts';
import type { Uses } from '../src/measure.ts';

const folder = mkdtempSync(join(tmpdir(), 'engine-effects-'));
after(() => rmSync(folder, { recursive: true }));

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
    ['x = a ? b : this.hasAbility("klutz")', '&& c', 'ability:klutz'],
    ['if (a) b(); else if (target?.hasAbility("klutz"))', 'return;', 'ability:klutz'],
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
    ['if (a || !this.hasAbility("klutz")', '&& b'],
    ['return !this.hasAbility("klutz")', '&& b'],
    ['if (a === this.hasAbility("klutz"))', 'return;'],
    // It's only on one side of a ternary, or in something separate.
    ['if (a ? b : this.hasAbility("klutz"))', 'return;'],
    ['if (a ? this.hasAbility("klutz") && b : c)', 'return;'],
    ['x = a ? this.hasAbility("klutz") && b : c', '&& d'],
    ['f(this.hasAbility("klutz") && a, b', '&& c'],
    ['x = this.hasAbility("klutz") && a; y = b', '&& c'],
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

test('a block about an effect moves to it, and the rest stay', () => {
  const file = join(folder, 'pokemon.js');
  const [start, klutz, between, other] = [
    'ignores() {\n    if (this.hasAbility("klutz")) ',
    'return true;',
    '\n    if (a) ',
    'return false;',
  ];
  const text = `${start}${klutz}${between}${other}\n  }`;
  writeFileSync(file, text);
  const ran = new Uint8Array(text.length).fill(1);
  ran.fill(0, start.length, start.length + klutz.length);
  ran.fill(0, text.indexOf(other), text.indexOf(other) + other.length);
  const place = { file, start: 0, end: text.length };
  const unused = { scenarios: [], random: 0 };

  const credit = (missed: string[]) => {
    const reports: Record<string, EffectReport> = {
      'engine:pokemon': { ...unused, missed: { ignores: missed } },
    };
    const effects: Record<string, EffectReport> = { 'ability:klutz': { ...unused } };
    creditEffects(reports, effects, {
      engine: [{ effect: 'engine:pokemon', name: 'ignores', place }],
      generation: 9,
      ran: new Map([[file, ran]]),
    });
    return [reports['engine:pokemon']?.missed, effects['ability:klutz']?.missed];
  };

  assert.deepEqual(credit([klutz, other]), [
    { ignores: [other] },
    { 'engine:pokemon ignores': [klutz] },
  ]);
  // Nothing is left under the method.
  assert.deepEqual(credit([klutz]), [{}, { 'engine:pokemon ignores': [klutz] }]);
  // A block that's excluded isn't in the report, so it isn't moved.
  assert.deepEqual(credit([other]), [{ ignores: [other] }, undefined]);
});

/** A method whose one block is about Klutz. */
const klutzFile = join(folder, 'battle.js');
const [klutzStart, klutz, klutzEnd] = [
  'ignores() {\n    if (this.hasAbility("klutz")) ',
  'return true;',
  '\n  }',
];
const klutzText = `${klutzStart}${klutz}${klutzEnd}`;
const ignores = [
  {
    effect: 'engine:pokemon',
    name: 'ignores',
    place: { file: klutzFile, start: 0, end: klutzText.length },
  },
];

const excluding = (effects: string[], ...blocks: Exclusion['blocks']) => [
  { reason: 'a test', needs: [], effects, blocks },
];

/**
 * Counts the method towards Klutz, with or without the block having run, and checks the
 * exclusions as coverage.ts does.
 */
function countKlutz(ranKlutz: boolean, exclusions: Exclusion[]) {
  writeFileSync(klutzFile, klutzText);
  const marks = new Uint8Array(klutzText.length).fill(1);

  if (!ranKlutz) {
    marks.fill(0, klutzStart.length, klutzStart.length + klutz.length);
  }

  const ran = new Map([[klutzFile, marks]]);
  const uses = new Map<string, Uses>();
  const generation = 9;
  const effects = reportEffects({
    callbacks: [],
    withoutCode: ['ability:klutz'],
    generation,
    uses,
    ran,
  });
  const engine = reportEffects({ callbacks: ignores, generation, uses, ran });
  const counted = countTowardsEffects(engine, effects, exclusions, {
    engine: ignores,
    generation,
    ran,
  });
  return {
    problems: exclusionProblems({ ...effects, ...engine }, exclusions),
    klutz: effects['ability:klutz']?.missed,
    engine: counted['engine:pokemon']?.missed,
    written: withoutExcluded(effects, exclusions)['ability:klutz']?.missed,
  };
}

test('an exclusion of a block moved to an effect is checked under that effect', () => {
  const exclusions = excluding([], {
    effect: 'ability:klutz',
    callback: 'engine:pokemon ignores',
    code: klutz,
  });
  // No battle runs it, so the exclusion is right, and the block is left out.
  assert.deepEqual(countKlutz(false, exclusions), {
    problems: [],
    klutz: { 'engine:pokemon ignores': [klutz] },
    engine: {},
    written: undefined,
  });
  // A battle runs it, so the exclusion is wrong.
  assert.deepEqual(countKlutz(true, exclusions).problems, [
    `ability:klutz engine:pokemon ignores has run this block, or no longer has it: ${klutz}`,
  ]);
});

test('a block about an excluded effect stays with the battle engine', () => {
  assert.deepEqual(countKlutz(false, excluding(['ability:klutz'])), {
    problems: [],
    klutz: undefined,
    engine: { ignores: [klutz] },
    written: undefined,
  });
});

test('a block excluded under its class is left out there, and not moved', () => {
  const exclusions = excluding([], { effect: 'engine:pokemon', callback: 'ignores', code: klutz });
  assert.deepEqual(countKlutz(false, exclusions), {
    problems: [],
    klutz: undefined,
    // Nothing is left to miss.
    engine: undefined,
    written: undefined,
  });
  assert.deepEqual(countKlutz(true, exclusions).problems, [
    `engine:pokemon ignores has run this block, or no longer has it: ${klutz}`,
  ]);
});
