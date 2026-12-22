// Tests that excluded code and outcomes are left out, and that a wrong exclusion is reported.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  exclusionProblems,
  outcomeExclusionProblems,
  unknownNeeds,
  withoutExcluded,
} from '../src/exclusions.ts';
import type { ExcludedOutcome } from '../src/exclusions.ts';
import { addOutcome, reportOutcomes } from '../src/outcome-report.ts';
import type { Tallies } from '../src/outcome-report.ts';

const effects = () => ({
  'ability:unused': { scenarios: [], random: 0, not_run: ['onStart'] },
  'move:used': {
    scenarios: ['attack/a'],
    random: 0,
    missed: { onHit: ['return;', 'return; (2)'] },
  },
});

const block = (code: string) => ({ effect: 'move:used', callback: 'onHit', code });

const whole = (callback: string) => [
  { reason: 'a test', needs: [], effects: [], blocks: [{ effect: 'move:used', callback }] },
];

const needing = (...needs: string[]) => [{ reason: 'a test', needs, effects: [], blocks: [] }];

test('excluded effects and blocks are left out', () => {
  const reason = 'a test';
  const all = effects();
  const exclusions = [
    { reason, needs: [], effects: ['ability:unused'], blocks: [] },
    { reason, needs: [], effects: [], blocks: [block('return;')] },
  ];
  assert.deepEqual(exclusionProblems(all, exclusions), []);
  const some = withoutExcluded(all, exclusions);
  assert.deepEqual(some, {
    'move:used': { scenarios: ['attack/a'], random: 0, missed: { onHit: ['return; (2)'] } },
  });
  assert.deepEqual(all, effects());
  // With nothing left, the parts that would be empty go too.
  const none = withoutExcluded(some, [
    { reason, needs: [], effects: [], blocks: [block('return; (2)')] },
  ]);
  assert.deepEqual(none, { 'move:used': { scenarios: ['attack/a'], random: 0 } });
});

test('an excluded block of a callback that no scenario runs is left alone', () => {
  const all = { 'move:used': { scenarios: [], random: 3, not_run: ['onHit'] } };
  const exclusions = [{ reason: 'a test', needs: [], effects: [], blocks: [block('return;')] }];
  assert.deepEqual(withoutExcluded(all, exclusions), all);
});

test('a whole callback that no battle runs is left out', () => {
  const all = { 'move:used': { scenarios: ['attack/a'], random: 0, not_run: ['onEnd', 'onHit'] } };
  assert.deepEqual(exclusionProblems(all, whole('onEnd')), []);
  const some = withoutExcluded(all, whole('onEnd'));
  assert.deepEqual(some['move:used']?.not_run, ['onHit']);
  assert.ok(!('not_run' in (withoutExcluded(some, whole('onHit'))['move:used'] ?? {})));
  // It ran, or Showdown no longer has it.
  assert.equal(exclusionProblems(some, whole('onEnd')).length, 1);
});

test('an exclusion that has run, even in a random battle, or is gone, is reported', () => {
  const all = { ...effects(), 'item:by-chance': { scenarios: [], random: 1 } };
  const problems = exclusionProblems(all, [
    {
      reason: 'a test',
      needs: [],
      effects: ['move:used', 'item:by-chance', 'item:gone', 'ability:unused', 'ability:unused'],
      blocks: [block('throw;')],
    },
  ]);
  assert.equal(problems.length, 5);
  assert.ok(problems.some(p => p.includes('move:used has run')));
  assert.ok(problems.some(p => p.includes('item:by-chance has run')));
  assert.ok(problems.some(p => p.includes("there's no item:gone")));
  assert.ok(problems.some(p => p.includes('ability:unused is excluded twice')));
  assert.ok(problems.some(p => p.includes('throw;')));
});

test('a need that Showdown has nothing by the name of is reported', () => {
  const data = {
    Abilities: { dancer: {} },
    Items: { powerherb: {} },
    Moves: { hail: {} },
    Pokedex: { zacian: {} },
    Conditions: { dynamax: {} },
  };
  const known = needing('ability:dancer', 'item:powerherb', 'move:hail', 'pokemon:zacian');
  assert.deepEqual(unknownNeeds({ data }, known), []);
  const wrong = needing('item:powerhreb', 'move:dancer', 'condition:dynamax');
  assert.deepEqual(unknownNeeds({ data }, wrong), [
    'Showdown has no item:powerhreb',
    'Showdown has no move:dancer',
    'Showdown has no condition:dynamax',
  ]);
});

test('a method called constructor is not mistaken for the one every object has', () => {
  const all = {
    'engine:side': { scenarios: [], random: 0, missed: { choose: ['return;'] } },
  };
  const exclusions = [
    {
      reason: 'a test',
      needs: [],
      effects: [],
      blocks: [{ effect: 'engine:side', callback: 'constructor', code: 'return;' }],
    },
  ];
  assert.deepEqual(withoutExcluded(all, exclusions), all);
  assert.equal(exclusionProblems(all, exclusions).length, 1);
});

/** Focus Band saving its holder in a random battle, with its other answer never given. */
function focusBand(): Tallies {
  const tallies: Tallies = new Map();
  const outcome = { effect: 'item:focusband', question: 'focusband', possible: [true, false] };
  addOutcome(tallies, { ...outcome, answer: true }, false);
  return tallies;
}

const excludingOutcomes = (...outcomes: ExcludedOutcome[]) => [
  { reason: 'a test', needs: [], effects: [], blocks: [], outcomes },
];

const focusBandGives = (answer: boolean | string) => ({
  effect: 'item:focusband',
  question: 'focusband',
  answer,
});

test('an excluded outcome is not missing', () => {
  const report = reportOutcomes(focusBand(), [focusBandGives(false)]);
  assert.deepEqual(report.get('item:focusband'), { focusband: { seen: [], missing: [true] } });
});

test('an excluded outcome that comes up, or never could, is wrong', () => {
  assert.deepEqual(
    outcomeExclusionProblems(focusBand(), excludingOutcomes(focusBandGives(false))),
    [],
  );
  assert.deepEqual(outcomeExclusionProblems(focusBand(), excludingOutcomes(focusBandGives(true))), [
    'item:focusband focusband true has come up',
  ]);
  assert.deepEqual(
    outcomeExclusionProblems(focusBand(), excludingOutcomes(focusBandGives('maybe'))),
    ['item:focusband focusband "maybe" can\'t come up at all, so it needn\'t be excluded'],
  );
  assert.deepEqual(
    outcomeExclusionProblems(
      focusBand(),
      excludingOutcomes(focusBandGives(false), focusBandGives(false)),
    ),
    ['item:focusband focusband false is excluded twice'],
  );
});
