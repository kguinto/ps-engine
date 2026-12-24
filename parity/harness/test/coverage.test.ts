// Tests what coverage.ts is built on: finding the blocks of code that haven't run, and
// measuring which effects run in a recorded battle.
//
// The first uses a small script written for the test. The second plays two of the repo's
// scenarios on the newest Showdown that's built, with a few effects in place of ps-data.
// Each needs counting to start before the code it counts is loaded, so this file mustn't
// load Showdown itself.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';

import { addRan, BlockCounter, hasRun, missedBlocks } from '../src/code-blocks.ts';
import type { Place, Ran } from '../src/code-blocks.ts';
import { measure } from '../src/measure.ts';

const folder = mkdtempSync(join(tmpdir(), 'coverage-'));
after(() => rmSync(folder, { recursive: true }));

const script = `
module.exports = {
  gen: 9,
  choose(n) {
    if (n === 1) {
      return 'one';
    }
    if (n === 2) {
      return 'two';
    }
    if (n === 3) return;
    if (n === 4) return;
    if (this.gen <= 5) return 'old';
    if (this.gen === 9) return 'now';
    return 'never';
  },
  unused() {
    return 'unused';
  },
};
`;

test('blocks that never ran are named by their code, over several battles', async () => {
  const file = join(folder, 'script.cjs');
  writeFileSync(file, script);
  const counter = await BlockCounter.start();
  const code = createRequire(import.meta.url)(file) as {
    choose: (n: number) => string | undefined;
    unused: () => string;
  };
  const [choose, unused] = (await counter.locate([code.choose, code.unused])) as [Place, Place];
  assert.ok(script.slice(choose.start, choose.end).startsWith('choose(n) {'));
  assert.ok(script.slice(unused.start, unused.end).startsWith('unused() {'));

  const total: Ran = new Map();
  const missed = () =>
    missedBlocks(script, total.get(choose.file) as Uint8Array, choose, 9).map(b => b.name);
  code.choose(1);
  addRan(total, await counter.ran());
  assert.ok(hasRun(total, choose));
  assert.ok(!hasRun(total, unused));
  // Everything after the first return is one stretch.
  assert.equal(missed().length, 1);

  // Nothing has run since, so the next battle starts from nothing.
  assert.ok(!hasRun(await counter.ran(), choose));

  code.choose(5);
  addRan(total, await counter.ran());
  // The older generation's block isn't there.
  assert.deepEqual(missed(), ["{ return 'two'; }", 'return;', 'return; (2)', "return 'never';"]);
  counter.stop();
});

test('a function counts every call, even once it is called often', async () => {
  const file = join(folder, 'often.cjs');
  writeFileSync(file, 'module.exports = list => list.filter(x => x > 1);\n');
  const counter = await BlockCounter.start();
  const often = createRequire(import.meta.url)(file) as (list: number[]) => number[];
  const [place] = (await counter.locate([often])) as [Place];

  // Often enough that V8 would optimize it, and stop counting its calls.
  for (let i = 0; i < 200_000; i += 1) {
    often([1, 2, 3]);
  }

  await counter.ran();
  often([1, 2, 3]);
  assert.ok(hasRun(await counter.ran(), place));
  assert.ok(!hasRun(await counter.ran(), place));
  counter.stop();
});

/** What's missed in generation 9 if `code` never ran and what's before it did. */
function missedAfter(before: string, code: string): string[] {
  const text = `${before}${code}`;
  const ran = new Uint8Array(text.length).fill(1, 0, before.length);
  return missedBlocks(text, ran, { file: '', start: 0, end: text.length }, 9).map(b => b.name);
}

/** What's missed in generation 9 in code made of these pieces, which ran if they're marked. */
function missedIn(pieces: [code: string, ran: boolean][]): string[] {
  const text = pieces.map(([code]) => code).join('');
  const ran = new Uint8Array(text.length);
  let at = 0;

  for (const [code, hasRan] of pieces) {
    ran.fill(hasRan ? 1 : 0, at, at + code.length);
    at += code.length;
  }

  return missedBlocks(text, ran, { file: '', start: 0, end: text.length }, 9).map(b => b.name);
}

test("running a block doesn't rename a later one with the same code", () => {
  for (const [firstRan, names] of [
    [false, ['return;', 'return; (2)']],
    [true, ['return; (2)']],
  ] as const) {
    const missed = missedIn([
      ['if (a) ', true],
      ['return;', firstRan],
      ['\n  if (b) ', true],
      ['return;', false],
    ]);
    assert.deepEqual(missed, names);
  }
});

test('a block is numbered by the same code anywhere before it, collapsed as its name is', () => {
  assert.deepEqual(
    missedIn([
      // Inside a longer block, with different whitespace, and in a comment.
      ['if (a) {  return\n  false; } // return false;\n', true],
      ['return false;', false],
      [' x;', true],
      ['return false; y();', false],
    ]),
    ['return false; (3)', 'return false; y();'],
  );
  // A long block's name shows only the start of its code, so only that has to match.
  const long = `f(${'1, '.repeat(70)}1);`;
  assert.deepEqual(
    missedIn([
      [`${long} g();`, false],
      [' x;', true],
      [`${long} h();`, false],
    ]),
    [`${long.slice(0, 120)}…`, `${long.slice(0, 120)}… (2)`],
  );
});

test('code that only runs in another generation is recognized after each kind of check', () => {
  for (const [before, code] of [
    ['if (this.gen <= 4) ', '{ old(); }'],
    ['if (this.battle.gen === 4 && x) ', '{ old(); }'],
    ['if (this.gen !== 9) ', 'return;'],
    ['if (x && this.gen <= 4 ', '&& old'],
    ['if (this.battle.gen >= 5 ', '|| old'],
    ['y = this.gen < 6 ', '? old'],
    ['if (x || this.gen <= 4 ', '&& old'],
    ['y = x && this.gen < 6 ', '? old'],
  ] as const) {
    assert.deepEqual(missedAfter(before, code), [], before + code);
  }

  for (const [before, code] of [
    ['if (this.gen >= 5) ', '{ now(); }'],
    // Either half could make this true.
    ['if (this.gen <= 4 || x) ', '{ now(); }'],
    ['if (this.gen >= 5 ', '&& now'],
    ['if (this.gen <= 4 ', '|| now'],
    ['y = this.gen > 5 ', '? now'],
    // What's before the check can be enough to get here.
    ['if ((x || this.gen <= 4) ', '&& now'],
    ['if (x && this.gen >= 5 ', '|| now'],
    ['y = x || this.gen < 6 ', '? now'],
    // Not a ternary.
    ['y = this.gen <= 4 ', '?? now'],
  ] as const) {
    assert.deepEqual(missedAfter(before, code), [code], before + code);
  }
});

test('an effect counts as used in the battles where its code runs', async () => {
  for (const [kind, ids] of Object.entries({
    abilities: ['roughskin', 'stickyhold'],
    items: ['lifeorb', 'leftovers'],
    moves: ['perishsong'],
  })) {
    mkdirSync(join(folder, kind));
    ids.forEach(id => writeFileSync(join(folder, kind, `${id}.json`), '{}'));
  }

  const parity = join(import.meta.dirname, '../..');
  const battle = (name: string, matches: boolean) => ({
    name,
    scenario: join(parity, 'scenarios', `${name}.json`),
    recording: join(parity, 'recordings', `${name}.json`),
    matches,
  });
  const {
    callbacks,
    engine,
    uses,
    ranInScenarios: ran,
    ranInMatching,
    generation,
  } = await measure({
    showdown: execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim(),
    gameData: folder,
    regulation: 'M-D',
    battles: [battle('attack/life-orb', true), battle('turn/leftovers-fastest-first', false)],
  });
  assert.equal(generation, 9);
  assert.deepEqual(uses.get('item:lifeorb'), { scenarios: ['attack/life-orb'], random: 0 });
  assert.deepEqual(uses.get('item:leftovers'), {
    scenarios: ['turn/leftovers-fastest-first'],
    random: 0,
  });
  assert.equal(uses.get('ability:stickyhold'), undefined);
  // Listed even so, including a function inside another object.
  const names = callbacks.map(c => `${c.effect} ${c.name}`);
  assert.ok(names.includes('ability:stickyhold onTakeItem'));
  assert.ok(names.includes('move:perishsong condition.onResidual'));
  // A move that isn't in ps-data has only its condition, which something else can start.
  assert.ok(names.includes('move:healblock condition.onTryHeal'));
  assert.ok(!names.includes('move:pursuit beforeTurnCallback'));
  // Conditions are all of Showdown's.
  assert.ok(names.includes('condition:brn onResidual'));

  // The battle engine's methods are measured the same way, but apart from effects.
  const method = (effect: string, name: string) =>
    engine.find(m => m.effect === effect && m.name === name) as { place: Place };
  assert.ok(hasRun(ran, method('engine:actions', 'getDamage').place));
  assert.ok(!hasRun(ran, method('engine:pokemon', 'getNature').place));
  assert.ok(hasRun(ran, method('engine:rules', 'teampreview.onTeamPreview').place));
  // The class's own constructor, not the one every object inherits.
  assert.ok(hasRun(ran, method('engine:pokemon', 'constructor').place));
  // Champions' version of a method, not the one it replaces.
  assert.match(method('engine:actions', 'modifyDamage').place.file, /champions.scripts\.js$/);
  assert.ok(!engine.some(m => m.name.endsWith('onValidateTeam')));

  // Only what ran in the battle that matches is kept apart.
  const effect = (name: string) => callbacks.find(c => c.effect === name) as { place: Place };
  assert.ok(hasRun(ranInMatching, effect('item:lifeorb').place));
  assert.ok(!hasRun(ranInMatching, effect('item:leftovers').place));

  const leftovers = effect('item:leftovers');
  const { file } = leftovers.place;
  const text = readFileSync(file, 'utf8');
  assert.deepEqual(missedBlocks(text, ran.get(file) as Uint8Array, leftovers.place, 9), []);
});
