// Tests how outcome-report.ts counts outcomes: only scenarios count, apart from the damage roll;
// a question with many answers needs two; the damage roll needs all 16, however many that is; and
// answers come out in order. Counting only the scenarios the engine matches leaves out random
// battles even for the damage roll.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { addOutcome, addTallies, countOutcomes, reportOutcomes } from '../src/outcome-report.ts';
import type { Tallies } from '../src/outcome-report.ts';
import { ENGINE } from '../src/outcomes.ts';
import type { Answer } from '../src/outcomes.ts';

const DAMAGE = Array.from({ length: 16 }, (_, i) => 85 + i);

/** Adds an answer to a question, from a scenario or a random battle. */
function add(
  tallies: Tallies,
  [effect, question]: [string, string],
  answer: Answer,
  possible: Answer[],
  inScenario: boolean,
  matches = false,
) {
  addOutcome(tallies, { effect, question, answer, possible }, inScenario, matches);
}

test('only scenarios count, and what is possible comes from every battle', () => {
  const tallies: Tallies = new Map();
  add(tallies, ['item:focusband', 'focusband'], false, [true, false], true);
  add(tallies, ['item:focusband', 'focusband'], true, [true, false], false);
  assert.deepEqual(reportOutcomes(tallies).get('item:focusband'), {
    focusband: { seen: [false], missing: [true] },
  });
});

test('the damage roll counts random battles, and needs all 16 values', () => {
  const tallies: Tallies = new Map();

  for (const value of DAMAGE.slice(1)) {
    add(tallies, [ENGINE, 'damage'], value, DAMAGE, false);
  }

  assert.deepEqual(reportOutcomes(tallies).get(ENGINE), {
    damage: { seen: DAMAGE.slice(1), missing: [85] },
  });
});

test('counting only matching scenarios leaves out the rest, even for the damage roll', () => {
  const tallies: Tallies = new Map();
  add(tallies, ['item:focusband', 'focusband'], false, [true, false], true, true);
  add(tallies, ['item:focusband', 'focusband'], true, [true, false], true);

  for (const value of DAMAGE) {
    add(tallies, [ENGINE, 'damage'], value, DAMAGE, false);
  }

  add(tallies, [ENGINE, 'damage'], 90, DAMAGE, true, true);
  add(tallies, [ENGINE, 'damage'], 91, DAMAGE, true, true);
  const report = reportOutcomes(tallies, [], 'matching');
  assert.deepEqual(report.get('item:focusband'), {
    focusband: { seen: [false], missing: [true] },
  });
  // Still all 16, not two.
  assert.deepEqual(report.get(ENGINE), {
    damage: { seen: [90, 91], missing: DAMAGE.filter(v => v !== 90 && v !== 91) },
  });
});

test('with more than 8 answers, two different ones are enough', () => {
  const moves = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'];
  const tallies: Tallies = new Map();
  add(tallies, ['move:sleeptalk', 'move'], 'c', moves, true);
  assert.deepEqual(reportOutcomes(tallies).get('move:sleeptalk')?.move, {
    seen: ['c'],
    missing: moves.filter(m => m !== 'c'),
    rule: 'two',
  });
  add(tallies, ['move:sleeptalk', 'move'], 'a', moves, true);
  assert.deepEqual(reportOutcomes(tallies).get('move:sleeptalk')?.move, {
    seen: ['a', 'c'],
    rule: 'two',
  });
});

test("threads' tallies add up, and answers are in order", () => {
  const one: Tallies = new Map();
  const two: Tallies = new Map();
  add(one, ['condition:confusion', 'turns'], 5, [2, 3, 4, 5], true);
  add(two, ['condition:confusion', 'turns'], 10, [10], true);
  add(two, ['condition:confusion', 'turns'], 2, [2, 3, 4, 5], true);
  addTallies(one, two);
  const report = reportOutcomes(one).get('condition:confusion');
  assert.deepEqual(report, { turns: { seen: [2, 5, 10], missing: [3, 4] } });
  assert.deepEqual(countOutcomes([report ?? {}]), { seen: 3, missing: 2 });
});
