// Tests choosing a build of Showdown, with made-up builds that have a regulation, don't have
// it, or can't be loaded.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { buildFor, buildOf, newestBuild } from '../src/builds.ts';
import type { Build } from '../src/builds.ts';
import type { Showdown } from '../src/showdown.ts';

/** The regulations that each build has. A build that isn't listed here can't be loaded. */
const regulations: Record<string, string[]> = {
  old: ['M-A'],
  middle: ['M-A', 'M-B'],
  new: ['M-B'],
};

const builds: Build[] = Object.keys(regulations).map(name => ({
  patch: name,
  commit: `${name}-commit`,
  regulation: 'M-B',
  dir: name,
}));

const load = (dir: string) => {
  const has = regulations[dir];

  if (!has) {
    throw new Error('no such file');
  }

  const all = () =>
    has.map(r => ({ id: r, mod: 'champions', name: `[Gen 9 Champions] VGC 2026 Reg ${r}` }));
  return { Dex: { formats: { all } } } as unknown as Showdown;
};

const broken = { ...builds[2], patch: 'broken', dir: 'broken' } as Build;

const chosen = (patch: string | null, regulation: string) =>
  buildFor(builds, { patch, regulation }, load).patch;

test('a scenario goes on its patch, or the newest build with its regulation', () => {
  assert.equal(chosen('old', 'M-A'), 'old');
  assert.equal(chosen(null, 'M-B'), 'new');
  assert.equal(chosen(null, 'M-A'), 'middle');
  assert.throws(() => chosen('gone', 'M-A'), /isn't built for patch gone/);
  assert.throws(() => chosen(null, 'M-Z'), /no build of Showdown has regulation M-Z/);
});

test('a build that cannot be loaded is an error, not a reason to use an older one', () => {
  const some = [...builds, broken];
  assert.throws(
    () => buildFor(some, { patch: null, regulation: 'M-B' }, load),
    /patch broken can't be loaded/,
  );
  // A newer one that has the regulation is found first.
  const older = [broken, ...builds];
  assert.equal(buildFor(older, { patch: null, regulation: 'M-B' }, load).patch, 'new');
});

test('a recording is played on the build it was made on', () => {
  assert.equal(buildOf(builds, { showdown: 'old-commit' }).patch, 'old');
  assert.throws(() => buildOf(builds, { showdown: 'abcdefghij' }), /Showdown abcdefg, which/);
  assert.equal(newestBuild(builds).patch, 'new');
  assert.throws(() => newestBuild([]), /no build/);
});

test('a singles scenario needs a singles format, which a build could lack', () => {
  assert.throws(
    () => buildFor(builds, { patch: null, regulation: 'M-B', game_type: 'singles' }, load),
    /no build of Showdown has regulation M-B/,
  );
});
