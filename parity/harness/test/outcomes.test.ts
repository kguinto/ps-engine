// Tests what outcomes.ts says about rolls, by playing recorded scenarios on the newest Showdown
// that's built: a miss, sleep's turns, a number of hits, Focus Band, and a roll a scenario forces,
// which has only one possible answer. Every roll in every scenario has to have an effect and a
// question, and every question has to be one that roll names use in `rolls.rs`, which is read
// as text so that no build is needed. Loaded Dice's number of hits, worked out from the draw, is
// checked directly, since few scenarios reach it.

import assert from 'node:assert/strict';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';

import { handlerQuestions } from '../src/handler-rolls.ts';
import {
  ENGINE,
  hitLoopQuestion,
  possibleAnswers,
  sideEffectQuestion,
  watchOutcomes,
} from '../src/outcomes.ts';
import type { Answer, Outcome } from '../src/outcomes.ts';
import { replay } from '../src/recorder.ts';
import type { Recording, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

const parity = join(import.meta.dirname, '../..');

const read = (folder: string, name: string): unknown =>
  JSON.parse(readFileSync(join(parity, folder, `${name}.json`), 'utf8'));

/** Every roll's outcome in a scenario, in order. */
function outcomesIn(name: string): Outcome[] {
  const outcomes: Outcome[] = [];
  const difference = replay(
    showdown,
    read('scenarios', name) as Scenario,
    read('recordings', name) as Recording,
    (battle, names) => watchOutcomes(battle, names, outcome => outcomes.push(outcome)),
  );
  assert.equal(difference, null);
  return outcomes;
}

/** The answers and possible answers to one question in a scenario. */
const answersIn = (name: string, effect: string, question: string) =>
  outcomesIn(name)
    .filter(o => o.effect === effect && o.question === question)
    .map(({ answer, possible }) => ({ answer, possible }));

/** The questions that roll names use, from `rolls.rs`: those in `questions!` and the boosts. */
function rollQuestions(): Set<string> {
  const text = readFileSync(join(parity, '../crates/ps-engine/src/rolls.rs'), 'utf8');
  const plain = text.slice(text.indexOf('questions! {'));
  const questions = [
    ...[...plain.matchAll(/^ {4}\w+ = "([a-z-]+)",$/gmu)].map(m => m[1]),
    ...[...text.matchAll(/^ {4}\(BoostStat::\w+, "([a-z-]+)", "([a-z-]+)"\),$/gmu)].flatMap(m => [
      m[1],
      m[2],
    ]),
  ] as string[];
  // So that a change to the file's layout can't make this pass by finding nothing.
  assert.ok(questions.includes('crit') && questions.includes('atk-up'), 'rolls.rs not read');
  return new Set(questions);
}

test('a miss is the engine answering no to accuracy', () => {
  assert.deepEqual(answersIn('attack/accuracy-miss', ENGINE, 'accuracy'), [
    { answer: false, possible: [true, false] },
  ]);
});

test("sleep's turns are 2 or 3", () => {
  assert.deepEqual(answersIn('condition/sleep-lasts-and-ends', 'condition:slp', 'turns'), [
    { answer: 3, possible: [2, 3] },
  ]);
});

test('the number of hits is drawn even when the first hit knocks out', () => {
  assert.deepEqual(
    answersIn('attack/multi-hit-move-knocks-out-with-its-first-hit', ENGINE, 'hits'),
    [{ answer: 4, possible: [2, 3, 4, 5] }],
  );
});

test('Focus Band saving its holder is its own roll', () => {
  assert.deepEqual(answersIn('item/focus-band-survives-knockout', 'item:focusband', 'focusband'), [
    { answer: true, possible: [true, false] },
  ]);
});

test('a roll that a scenario forces has only one possible answer', () => {
  // Bullet Seed's accuracy is 100, so `randomChance(100, 100)` can only say yes.
  const accuracy = answersIn(
    'attack/multi-hit-move-knocks-out-with-its-first-hit',
    ENGINE,
    'accuracy',
  );
  assert.ok(accuracy.length > 0);
  assert.ok(accuracy.every(({ possible }) => possible.length === 1 && possible[0] === true));
});

test('the damage roll is 85 to 100, from 100 less `random(16)`', () => {
  const [damage] = answersIn('item/focus-band-survives-knockout', ENGINE, 'damage');
  assert.deepEqual(
    damage?.possible.toSorted((a, b) => Number(a) - Number(b)),
    Array.from({ length: 16 }, (_, i) => 85 + i),
  );
});

/** An answer that's the call's result itself. */
const same = (a: unknown) => a as Answer;

test("what's possible comes from the call", () => {
  assert.deepEqual(possibleAnswers({ kind: 'chance', args: [0, 10], drawn: 'roll' }, same), [
    false,
  ]);
  assert.deepEqual(possibleAnswers({ kind: 'chance', args: [10, 10], drawn: 'roll' }, same), [
    true,
  ]);
  assert.deepEqual(
    possibleAnswers({ kind: 'sample', args: [[2, 3, 3]], drawn: 'roll' }, same),
    [2, 3],
  );
  assert.deepEqual(possibleAnswers({ kind: 'random', args: [5, 7], drawn: 'roll' }, same), [5, 6]);
  assert.deepEqual(
    possibleAnswers({ kind: 'random', args: [2], drawn: 'roll' }, r => 5 - (r as number)),
    [5, 4],
  );
});

/** The numbers of hits a hit loop's `random` with these arguments could give. */
function hitsFrom(args: number[]): Answer[] {
  const call = { kind: 'random' as const, args, drawn: 'roll' as const };
  const asked = hitLoopQuestion(call);
  assert.ok(asked && typeof asked === 'object' && asked.question === 'hits');
  return possibleAnswers(call, asked.answer ?? same).toSorted((a, b) => Number(a) - Number(b));
}

test("Loaded Dice's hits are worked out from the draw", () => {
  // `5 - random(2)` for a move that hits 2 to 5 times, `10 - random(7)` for 10.
  assert.deepEqual(hitsFrom([2]), [4, 5]);
  assert.deepEqual(hitsFrom([7]), [4, 5, 6, 7, 8, 9, 10]);
  assert.equal(hitLoopQuestion({ kind: 'random', args: [3], drawn: 'roll' }), undefined);
  assert.equal(hitLoopQuestion({ kind: 'random', args: [2, 6], drawn: 'roll' }), 'hits');
});

test('a side effect is asked as what it does', () => {
  assert.equal(sideEffectQuestion({ status: 'brn' }), 'brn');
  assert.equal(sideEffectQuestion({ volatileStatus: 'flinch' }), 'flinch');
  assert.equal(sideEffectQuestion({ boosts: { spd: -1 } }), 'spd-down');
  assert.equal(sideEffectQuestion({ self: { boosts: { atk: 1 } } }), 'atk-up');
  assert.equal(
    sideEffectQuestion({ self: { boosts: { atk: 1, def: 1, spa: 1, spd: 1, spe: 1 } } }),
    'all-up',
  );
  assert.equal(sideEffectQuestion({ status: 'slp' }), 'effect');
});

test("the table's questions are ones roll names use", () => {
  const known = rollQuestions();
  assert.deepEqual(
    handlerQuestions().filter(q => !known.has(q)),
    [],
  );
});

test('every roll in every scenario has an effect and a question roll names use', () => {
  const known = rollQuestions();
  const commit = (read('.', 'exercised') as { showdown: string }).showdown;
  const names = globSync('scenarios/**/*.json', { cwd: parity })
    .map(file => file.replace(/^scenarios.(.*)\.json$/u, '$1').replaceAll('\\', '/'))
    .filter(name => (read('recordings', name) as Recording).showdown === commit);
  const unknown = new Set<string>();

  // `outcomesIn` throws for a roll with no question, naming its effect.
  for (const name of names) {
    for (const { effect, question } of outcomesIn(name)) {
      if (!known.has(question)) {
        unknown.add(`${effect} ${question} in ${name}`);
      }
    }
  }

  assert.ok(names.length > 100);
  assert.deepEqual([...unknown], []);
});
