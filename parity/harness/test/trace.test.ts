// Tests the tracer, on the newest Showdown that's built.
//
// A spread move with Life Orb checks where events are placed in the log, and that a
// damage calculation shows each step with the effects that changed it. Effects that
// Showdown runs without `runEvent` are shown once each, under the names coverage uses.
// Each roll has Showdown's stack trace. Random battles check that tracing doesn't change
// what Showdown does and that every calculation adds up. A recording that's been altered
// is refused, and so is a scenario whose choices don't fit the battle, as playing it again
// would refuse it.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { addsUp } from '../src/damage.ts';
import { randomScenario } from '../src/random.ts';
import { record } from '../src/recorder.ts';
import type {
  CalculationStep,
  DamageTrace,
  PokemonSet,
  Recording,
  Scenario,
  TraceEvent,
} from '../src/scenario.ts';
import { trace } from '../src/trace.ts';
import { showdown } from './showdown.ts';

const source = { showdown: 'test', scenario: 'test' };

const set = (
  species: string,
  ability: string,
  moves: string[],
  more: Partial<PokemonSet> = {},
): PokemonSet => ({
  nickname: null,
  species,
  gender: 'M',
  shiny: false,
  ability,
  item: null,
  nature: 'serious',
  stat_points: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 },
  moves,
  ...more,
});

const battle = (p1: PokemonSet[], p2: PokemonSet[], ...choices: [string, string][]): Scenario => ({
  about: 'a test',
  expect: [],
  regulation: 'M-D',
  patch: null,
  seed: 'sodium,01',
  players: [
    { name: 'Red', team: p1 },
    { name: 'Blue', team: p2 },
  ],
  choices: choices.map(([a, b]) => ({ p1: a, p2: b })),
});

/** Garchomp with Life Orb uses Rock Slide on two Snorlax. */
const lifeOrb = battle(
  [
    set('garchomp', 'roughskin', ['rockslide'], { item: 'lifeorb' }),
    set('metagross', 'clearbody', ['protect']),
  ],
  [set('snorlax', 'thickfat', ['protect', 'rest']), set('snorlax', 'thickfat', ['rest'])],
  ['team 12', 'team 12'],
  ['move 1, move 1', 'move 2, move 1'],
);

/** The damage calculations among some events, with where each ended. */
const damage = (events: TraceEvent[]): (DamageTrace & { at: number })[] =>
  events.flatMap(e => (e.kind === 'damage' ? [{ ...e.trace, at: e.at }] : []));

test('events are placed in the log, and damage is shown step by step', () => {
  const recording = record(showdown, lifeOrb, source);
  const { steps } = trace(showdown, lifeOrb, recording);
  assert.equal(steps.length, recording.steps.length);

  for (const [i, { events }] of steps.entries()) {
    const { log, rolls } = recording.steps[i] as Recording['steps'][number];
    assert.ok(events.every(e => e.at >= 0 && e.at <= log.length));
    const drawn = events.filter(e => e.kind === 'draw' && e.source === 'roll');
    assert.deepEqual(
      drawn.map(e => (e.kind === 'draw' ? e.possible : 0)),
      rolls.map(([possible]) => possible),
    );
  }

  const turn = recording.steps[2] as Recording['steps'][number];
  const calculations = damage(steps[2]?.events ?? []);
  assert.equal(calculations.length, 2);

  for (const calculation of calculations) {
    const { user, move, steps: parts, at } = calculation;
    assert.deepEqual([user, move], ['p1a', 'rockslide']);
    assert.ok(calculation.adds_up);
    // The calculation ends after the move line and before the damage it causes.
    assert.ok(turn.log[at - 1]?.startsWith('|move|p1a: Garchomp|Rock Slide'));
    const spread = parts.find(p => p.name === 'spread');
    assert.equal(spread?.modifier, 3072);
    const final = parts.find(p => p.name === 'final');
    assert.deepEqual(
      final?.effects.map(e => [e.effect, e.holder, e.modifier]),
      [['item:lifeorb', 'p1a', 5324]],
    );
  }

  // Life Orb's recoil is an effect that wrote a line, after the damage lines.
  const recoil = steps[2]?.events.find(
    e => e.kind === 'effect' && e.trace.event === 'AfterMoveSecondarySelf',
  );
  assert.ok(recoil?.kind === 'effect' && recoil.trace.wrote);
  assert.ok(turn.log[recoil.at - 1]?.includes('[from] item: Life Orb'));
});

test("each roll has Showdown's stack trace, and nothing else does", () => {
  const { steps, stacks } = trace(showdown, lifeOrb, record(showdown, lifeOrb, source));
  const draws = steps.flatMap(({ events }) => events.flatMap(e => (e.kind === 'draw' ? [e] : [])));
  assert.ok(draws.some(d => d.source !== 'roll'));

  for (const { source: drawnFor, stack } of draws) {
    assert.equal(stack === null, drawnFor !== 'roll');
  }

  // Each is kept once, and in Showdown's source rather than its build.
  assert.equal(new Set(stacks.map(s => JSON.stringify(s))).size, stacks.length);
  assert.ok(stacks.flat().every(f => /^(?:sim|data)\/.+\.ts$/.test(f.file) && f.line > 0));
  const first = draws.find(d => d.roll === 0);
  const calls = stacks[first?.stack ?? -1]?.map(f => f.call);
  assert.deepEqual(calls?.slice(0, 3), [
    'PRNG.randomChance',
    'Battle.randomChance',
    'BattleActions.hitStepAccuracy',
  ]);
});

/** What effects did in a battle's trace, as "effect holder event". */
function effectsIn(scenario: Scenario): string[] {
  const { steps } = trace(showdown, scenario, record(showdown, scenario, source));
  return steps.flatMap(({ events }) =>
    events.flatMap(e =>
      e.kind === 'effect' ? [`${e.trace.effect} ${e.trace.holder} ${e.trace.event}`] : [],
    ),
  );
}

test('effects that Showdown calls directly are shown, by the names coverage uses', () => {
  const effects = effectsIn(
    battle(
      [set('pelipper', 'drizzle', ['tailwind']), set('snorlax', 'thickfat', ['superfang'])],
      [
        set('snorlax', 'thickfat', ['protect']),
        set('snorlax', 'thickfat', ['amnesia'], { item: 'leftovers' }),
      ],
      ['team 12', 'team 12'],
      ['move 1, move 1 2', 'move 1, move 1'],
    ),
  );

  for (const effect of [
    'ability:drizzle p1a SwitchIn',
    'condition:raindance null durationCallback',
    'condition:raindance null FieldStart',
    'move:tailwind p1 durationCallback',
    'move:tailwind p1 SideStart',
    'move:superfang p1b damageCallback',
    'item:leftovers p2b Residual',
  ]) {
    assert.ok(effects.includes(effect), `${effect} isn't in:\n${effects.join('\n')}`);
  }
});

test('a spread move asks each effect once', () => {
  const effects = effectsIn(
    battle(
      [set('garchomp', 'roughskin', ['rockslide']), set('metagross', 'clearbody', ['irondefense'])],
      [set('snorlax', 'thickfat', ['protect']), set('snorlax', 'thickfat', ['protect'])],
      ['team 12', 'team 12'],
      ['move 1, move 1', 'move 1, move 1'],
    ),
  );
  assert.deepEqual(
    effects.filter(effect => effect.endsWith(' TryHit')),
    ['move:protect p2a TryHit', 'move:protect p2b TryHit'],
  );
});

test('a speed is shown when it changes, and an accuracy before its roll', () => {
  const scenario = battle(
    [
      set('pelipper', 'keeneye', ['tailwind', 'trickroom']),
      set('snorlax', 'thickfat', ['dynamicpunch', 'rest']),
    ],
    [set('snorlax', 'thickfat', ['doubleteam', 'rest']), set('snorlax', 'thickfat', ['rest'])],
    ['team 12', 'team 12'],
    ['move 1, move 2', 'move 1, move 1'],
    ['move 2, move 1 1', 'move 2, move 1'],
  );
  const { steps } = trace(showdown, scenario, record(showdown, scenario, source));
  const events = steps.flatMap(s => s.events);
  const speeds = events.flatMap(e =>
    e.kind === 'speed' && e.trace.who === 'p1b' ? [e.trace] : [],
  );
  assert.deepEqual(
    speeds.map(s => [s.result, s.steps.map(({ name }) => name)]),
    [
      [50, ['stat']],
      [100, ['stat', 'modifiers']],
      [-100, ['stat', 'modifiers', 'trick-room']],
    ],
  );
  assert.equal(speeds[1]?.steps[1]?.effects[0]?.effect, 'move:tailwind');

  const at = events.findIndex(e => e.kind === 'accuracy' && e.trace.move === 'dynamicpunch');
  const accuracy = events[at];
  const roll = events.slice(at).find(e => e.kind === 'draw' && e.source === 'roll');
  assert.ok(accuracy?.kind === 'accuracy' && accuracy.trace.adds_up);
  assert.equal(accuracy.trace.result, 37);
  assert.deepEqual(
    accuracy.trace.steps.map(s => [s.name, s.to, s.stage]),
    [
      ['move', 50, null],
      ['stage', 37, -1],
    ],
  );
  assert.ok(roll?.kind === 'draw' && roll.possible === 100);
});

test('tracing random battles changes nothing, and every calculation adds up', () => {
  for (let n = 1; n <= 20; n += 1) {
    const scenario = randomScenario(showdown, 'M-D', n);
    const recording = record(showdown, scenario, source);
    const { steps } = trace(showdown, scenario, recording);

    for (const event of steps.flatMap(s => s.events)) {
      if (event.kind === 'damage' || event.kind === 'speed' || event.kind === 'accuracy') {
        assert.ok(event.trace.adds_up, JSON.stringify(event.trace));
      }
    }
  }
});

test("tracing checks the scenario's choices and the battle's end", () => {
  const scenario = randomScenario(showdown, 'M-D', 1);
  const recording = record(showdown, scenario, source);
  const after = { ...scenario, choices: [...scenario.choices, { p1: 'move 1', p2: 'move 1' }] };
  assert.throws(() => trace(showdown, after, recording), /goes on after the battle is over/);
  const oneSided = structuredClone(scenario);
  delete oneSided.choices[0]?.p2;
  assert.throws(() => trace(showdown, oneSided, recording), /step 1 asks p1 and p2, not p1/);
});

test('a recording that has been altered is refused', () => {
  const recording = record(showdown, lifeOrb, source);
  const altered = structuredClone(recording);
  const turn = altered.steps[2] as Recording['steps'][number];
  turn.log[1] = '|move|p1a: Garchomp|Earthquake|p2a: Snorlax';
  assert.throws(
    () => trace(showdown, lifeOrb, altered),
    /doesn't play the same: \/steps\/2\/log\/1/,
  );
});

/** A step of a damage calculation, for testing whether steps add up. */
const step = (name: string, from: number | null, to: number): CalculationStep => ({
  name,
  from,
  to,
  modifier: null,
  stage: null,
  effects: [],
});

test('a calculation adds up only if each step starts where the last ended', () => {
  const steps = [step('base-power', 75, 90), step('base-damage', null, 10), step('add-2', 10, 12)];
  assert.ok(addsUp(steps, 12));
  assert.ok(!addsUp(steps, 13));
  assert.ok(!addsUp([...steps, step('random', 11, 10)], 10));
  // A step that doesn't say what went in doesn't pass.
  assert.ok(!addsUp([...steps, step('random', null, 10)], 10));
  // Before the damage itself, steps aren't a chain.
  assert.ok(addsUp([step('base-power', 75, 90), step('base-damage', null, 10)], 10));
});
