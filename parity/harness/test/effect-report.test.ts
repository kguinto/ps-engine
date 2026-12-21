// Tests how measurements become an effect's entry in `parity/exercised.json`, with
// measurements made by hand over a small script.

import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';

import { reportEffects } from '../src/effect-report.ts';

const folder = mkdtempSync(join(tmpdir(), 'effect-report-'));
after(() => rmSync(folder, { recursive: true }));

const script = 'onStart() { if (a) { b(); } } onEnd() { c(); }';

test('an entry has capped counts, functions that never ran, and blocks missed', () => {
  const file = join(folder, 'script.js');
  writeFileSync(file, script);
  const middle = script.indexOf('onEnd');
  const place = (start: number, end: number) => ({ file, start, end });
  // All of onStart ran except its inner block, and none of onEnd.
  const marks = new Uint8Array(script.length).fill(1, 0, middle);
  const block = script.indexOf('{ b(); }');
  marks.fill(0, block, block + '{ b(); }'.length);

  const effects = reportEffects({
    generation: 9,
    callbacks: [
      { effect: 'move:used', name: 'onStart', place: place(0, middle) },
      { effect: 'move:used', name: 'onEnd', place: place(middle, script.length) },
      { effect: 'item:unused', name: 'onEnd', place: place(middle, script.length) },
    ],
    withoutCode: ['ability:levitate', 'ability:stall'],
    uses: new Map([
      ['move:used', { scenarios: ['turn/b', 'attack/a'], random: 500 }],
      ['ability:levitate', { scenarios: ['ability/a'], random: 1 }],
    ]),
    ran: new Map([[file, marks]]),
  });
  assert.deepEqual(effects, {
    'move:used': {
      scenarios: ['attack/a', 'turn/b'],
      random: 20,
      not_run: ['onEnd'],
      missed: { onStart: ['{ b(); }'] },
    },
    'item:unused': { scenarios: [], random: 0, not_run: ['onEnd'] },
    'ability:levitate': { scenarios: ['ability/a'], random: 1 },
    'ability:stall': { scenarios: [], random: 0 },
  });
});
