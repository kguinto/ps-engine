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
  const missed = () => missedBlocks(script, total.get(choose.file) as Uint8Array, choose, 9);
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
  const battle = (name: string) => ({
    name,
    scenario: join(parity, 'scenarios', `${name}.json`),
    recording: join(parity, 'recordings', `${name}.json`),
  });
  const {
    callbacks,
    uses,
    ranInScenarios: ran,
    generation,
  } = await measure({
    showdown: execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim(),
    gameData: folder,
    battles: [battle('attack/life-orb'), battle('turn/leftovers-fastest-first')],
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
  // Conditions are all of Showdown's.
  assert.ok(names.includes('condition:brn onResidual'));

  const leftovers = callbacks.find(c => c.effect === 'item:leftovers') as { place: Place };
  const { file } = leftovers.place;
  const text = readFileSync(file, 'utf8');
  assert.deepEqual(missedBlocks(text, ran.get(file) as Uint8Array, leftovers.place, 9), []);
});
