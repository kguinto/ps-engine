// Tests runs of record.ts, on the newest Showdown that's built.
//
// - Several scenarios in one run: one that fails is named and makes the run fail, but
//   doesn't stop the ones after it from being recorded.
// - Random battles with a part that isn't less than the number of parts, as
//   `cargo xtask parity explore` asks for: the part only says where to start, so
//   counting goes on from battle part + 1, and a part past the count records nothing.
// - A random battle that fails is named and makes the run fail, but the rest of its part
//   is still recorded.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';

import { randomScenario } from '../src/random.ts';
import type { Recording, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

const harness = resolve(import.meta.dirname, '..');

test('a scenario that fails is named, and the rest are still recorded', t => {
  const folder = mkdtempSync(join(tmpdir(), 'record-'));
  t.after(() => rmSync(folder, { recursive: true }));

  const dir = execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim();
  const good = resolve(harness, '../scenarios/turn/leftovers-fastest-first.json');
  const scenario = JSON.parse(readFileSync(good, 'utf8')) as Scenario;
  const versions = [{ patch: 'test', commit: 'test', regulation: scenario.regulation, dir }];
  const bad = join(folder, 'bad.json');
  writeFileSync(bad, JSON.stringify({ ...scenario, expect: ['no such text'] }));

  const outputs = [
    join(folder, 'bad-recording.json'),
    join(folder, 'good-recording.json'),
  ] as const;
  const run = spawnSync(
    'node',
    [
      join(harness, 'src/record.ts'),
      'scenario',
      JSON.stringify(versions),
      bad,
      outputs[0],
      good,
      outputs[1],
    ],
    { encoding: 'utf8' },
  );

  assert.equal(run.status, 1);
  assert.ok(run.stderr.includes(`couldn't record ${bad}: `), run.stderr);
  assert.ok(run.stderr.includes('no such text'), run.stderr);
  assert.ok(!run.stderr.includes(good), run.stderr);
  assert.ok(!existsSync(outputs[0]));
  const recording = JSON.parse(readFileSync(outputs[1], 'utf8')) as Recording;
  assert.ok(recording.steps.length > 0);
});

test('a random part not less than the number of parts starts there', t => {
  const folder = mkdtempSync(join(tmpdir(), 'record-'));
  t.after(() => rmSync(folder, { recursive: true }));

  const dir = execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim();
  const versions = JSON.stringify([{ patch: 'test', commit: 'test', regulation: 'M-D', dir }]);
  const random = (to: string, count: string, part: string, parts: string) =>
    execFileSync(
      'node',
      [join(harness, 'src/record.ts'), 'random', versions, count, to, part, parts],
      { encoding: 'utf8' },
    );

  // Battles 4 and 6, as part 1 of 2 would record, without battle 2.
  const started = join(folder, 'started');
  random(started, '6', '3', '2');
  assert.deepEqual(readdirSync(started).toSorted(), ['4.json', '6.json']);
  const battle = JSON.parse(readFileSync(join(started, '4.json'), 'utf8')) as {
    scenario: Scenario;
  };
  assert.deepEqual(battle.scenario, randomScenario(showdown, 'M-D', 4));

  // A part at or past the count records nothing, without an error.
  const past = join(folder, 'past');
  random(past, '6', '6', '1');
  assert.deepEqual(readdirSync(past), []);
});

test('a random battle that fails is named, and the rest are still recorded', t => {
  const folder = mkdtempSync(join(tmpdir(), 'record-'));
  t.after(() => rmSync(folder, { recursive: true }));

  const dir = execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim();
  const versions = JSON.stringify([{ patch: 'test', commit: 'test', regulation: 'M-D', dir }]);

  // A folder where battle 4's file goes makes writing it fail, whatever the battle holds.
  mkdirSync(join(folder, '4.json'));
  const run = spawnSync(
    'node',
    [join(harness, 'src/record.ts'), 'random', versions, '6', folder, '1', '2'],
    { encoding: 'utf8' },
  );

  assert.equal(run.status, 1);
  assert.ok(run.stderr.includes("couldn't record random battle 4: "), run.stderr);
  assert.ok(!run.stderr.includes('random battle 2'), run.stderr);
  assert.ok(!run.stderr.includes('random battle 6'), run.stderr);

  for (const n of [2, 6]) {
    const battle = JSON.parse(readFileSync(join(folder, `${n}.json`), 'utf8')) as {
      recording: Recording;
    };
    assert.ok(battle.recording.steps.length > 0);
  }
});
