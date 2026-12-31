// Tests that two battles have the same outline when only who took part differs, and not when
// anything else that happened does.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { compareOutlines, outline } from '../src/battle-outline.ts';
import type { Cast } from '../src/battle-outline.ts';
import type { Snapshot, Step } from '../src/scenario.ts';

const state = { weather: {}, terrain: {}, field: {}, sides: [] } as unknown as Snapshot;
const step = (...log: string[]) => ({ log, state }) as Step;
const cast = (name: string, filler: string): Cast => [
  { names: [name, 'Bench'], original: 1, fillers: [[filler], []] },
  { names: ['Garchomp'], original: 1, fillers: [[]] },
];

const before = step(
  '|move|p1a: Snorlax|Nasty Plot|p1a: Snorlax',
  '|-boost|p1a: Snorlax|spa|2',
  '|move|p2a: Garchomp|Slash|p1a: Snorlax',
  '|split|p1',
  '|-damage|p1a: Snorlax|200/235',
  '|-damage|p1a: Snorlax|86/100',
);

/** What differs between `before` and a copy of it with Dondozo and Curse. */
const differs = (...log: string[]) =>
  compareOutlines(
    outline([before], cast('Snorlax', 'Nasty Plot')),
    outline([step(...log)], cast('Dondozo', 'Curse')),
  );

const same = [
  '|move|p1a: Dondozo|Curse|p1a: Dondozo',
  '|-boost|p1a: Dondozo|def|1',
  '|move|p2a: Garchomp|Slash|p1a: Dondozo',
  '|split|p1',
  '|-damage|p1a: Dondozo|190/225',
  '|-damage|p1a: Dondozo|85/100',
];

test('another Pokémon, another filler and other damage are the same outline', () => {
  assert.deepEqual(differs(...same), { apart: 0, first: null });
});

test('lines about a Pokémon that only fills a team are left out', () => {
  assert.equal(differs(...same, '|switch|p1a: Bench|Bench, L50|100/100').first, null);
});

test('a critical hit, another order and a knockout are different', () => {
  assert.equal(
    differs(...same.slice(0, 3), '|-crit|p1a: Dondozo', ...same.slice(3)).first,
    '|-damage|p1a|part became |-crit|p1a',
  );
  assert.equal(differs(...same.slice(2), ...same.slice(0, 2)).apart, 1);
  assert.equal(
    differs(...same.slice(0, 3), '|-damage|p1a: Dondozo|0 fnt').first,
    '|-damage|p1a|part became |-damage|p1a|0 fnt',
  );
});

test('a change to a stat that something else made is kept', () => {
  const [move, raised, ...rest] = same as [string, string, ...string[]];
  assert.equal(
    differs(move, raised, '|-heal|p1a: Dondozo|225/225|[from] item: Leftovers', ...rest).first,
    '|move|p2a|Slash|p1a became |-heal|p1a|full|[from] item: Leftovers',
  );
  assert.equal(
    differs(...same, '|-unboost|p1a: Dondozo|def|1').first,
    'state {"weather":{},"terrain":{},"field":{}} became |-unboost|p1a|def|1',
  );
});

/** Audino swapping Klutz for Snorlax's ability, which replaced another. */
const swapped = (ability: string): Cast => [
  { names: ['Audino'], original: 1, fillers: [[]] },
  { names: ['Snorlax'], original: 1, fillers: [[ability]] },
];
const swap = (ability: string) =>
  step(`|-activate|p1a: Audino|move: Skill Swap|${ability}|Klutz|[of] p2a: Snorlax`);

test("an ability in place of another counts in a line that names it as its [of]'s", () => {
  assert.deepEqual(
    compareOutlines(
      outline([swap('Honey Gather')], swapped('Honey Gather')),
      outline([swap('Thick Fat')], swapped('Thick Fat')),
    ),
    { apart: 0, first: null },
  );
});
