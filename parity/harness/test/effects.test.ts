// Tests listing effects' functions when ps-data has an effect the build doesn't, as an older
// patch's build lacks an ability added since: it throws, unless the caller asks for the missing
// effects, which are then skipped and named. Uses a small stand-in for ps-data's `data` folder,
// in a temporary folder, and the newest Showdown that's built.

import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';

import { effectCallbacks } from '../src/effects.ts';
import { showdown } from './showdown.ts';

const gameData = mkdtempSync(join(tmpdir(), 'effects-test-'));

for (const folder of ['abilities', 'items', 'moves']) {
  mkdirSync(join(gameData, folder));
}

writeFileSync(join(gameData, 'abilities/drizzle.json'), '{}');
writeFileSync(join(gameData, 'abilities/notinthisbuild.json'), '{}');

after(() => {
  rmSync(gameData, { recursive: true });
});

test('an effect the build lacks is skipped and named when asked for', () => {
  const absent: string[] = [];
  const effects = effectCallbacks(showdown, gameData, absent).map(({ effect }) => effect);
  assert.deepEqual(absent, ['ability:notinthisbuild']);
  assert.ok(effects.includes('ability:drizzle'));
  assert.ok(!effects.includes('ability:notinthisbuild'));
});

test('an effect the build lacks is an error otherwise', () => {
  assert.throws(
    () => effectCallbacks(showdown, gameData),
    /ps-data has the ability notinthisbuild, but this version of Showdown doesn't/,
  );
});
