// Tests recording several scenarios in one run of record.ts, on the newest Showdown
// that's built: one that fails is named and makes the run fail, but doesn't stop the
// ones after it from being recorded.

import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';

import type { Recording, Scenario } from '../src/scenario.ts';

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
