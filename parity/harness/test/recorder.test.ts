// Tests the recorder, on the newest Showdown that's built.
//
// Small battles check what a recording holds and how ties and targets are named:
// move order, the end of a turn, weather and terrain, each change of the weather in one
// use, Magician, and Encore replacing a move. A random battle is always the same
// battle, and a scenario whose choices make no sense is refused. A roll's possible
// results are counted as Showdown counts them. Playing a recording again is tested in
// playback.test.ts.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { randomScenario } from '../src/random.ts';
import { battleLines, possibleResults, record } from '../src/recorder.ts';
import { repeatedNames } from '../src/repeated-names.ts';
import type { PokemonSet, Recording, RollValue, Scenario } from '../src/scenario.ts';
import { showdown } from './showdown.ts';

const source = { showdown: 'test', scenario: 'test' };

const set = (
  species: string,
  ability: string,
  moves: string[],
  more: Partial<PokemonSet> = {},
) => ({
  nickname: null,
  species,
  gender: 'M' as const,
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

const named = (recording: Recording): Record<string, RollValue> =>
  Object.fromEntries(recording.steps.flatMap(s => Object.entries(s.named)));

/** The order recorded under `name`, which has to be there. */
const orderIn = (names: Record<string, RollValue>, name: string): string[] => {
  const value = names[name];
  assert.ok(value && 'order' in value, `no order named ${name}`);
  return value.order;
};

test('a recording has what happened at each step', () => {
  const garchomp = set('garchomp', 'roughskin', ['protect', 'rockslide']);
  const { setup, steps, winner } = record(
    showdown,
    battle(
      [garchomp, garchomp],
      [garchomp, garchomp],
      ['team 12', 'team 12'],
      ['move 1, move 1', 'move 1, move 1'],
    ),
    source,
  );
  assert.equal(setup.sides[0]?.pokemon[0]?.position, null);
  assert.equal(setup.sides[0]?.pokemon[0]?.maxhp, 183);
  assert.equal(steps.length, 3);
  assert.equal(steps[0]?.log.at(-1), '|teampreview|4');
  assert.equal(steps[1]?.state.sides[1]?.pokemon[1]?.position, 'p2b');
  assert.ok(steps[2]?.log.includes('|-singleturn|p1a: Garchomp|Protect'));
  assert.equal(winner, null);
});

test('speed ties are named after their moment', () => {
  const garchomp = set('garchomp', 'roughskin', ['protect', 'rockslide']);
  const recording = record(
    showdown,
    battle(
      [garchomp, garchomp],
      [garchomp, garchomp],
      ['team 12', 'team 12'],
      ['move 2, move 2', 'move 2, move 2'],
    ),
    source,
  );
  const names = named(recording);
  const all = ['p1a', 'p1b', 'p2a', 'p2b'];
  const order = orderIn(names, 't1:start:move-order');
  const [first] = order;
  assert.ok(first);
  assert.deepEqual(order.toSorted(), all);
  assert.deepEqual(orderIn(names, 't0:switch-in:effect-order').toSorted(), all);
  // Once the first has moved, the other three are tied again.
  const rest = all.filter(p => p !== first);
  assert.deepEqual(orderIn(names, `t1:after-${first}:move-order`).toSorted(), rest);
  // The log agrees with the order, up to the first one to be knocked out.
  const moves = recording.steps[2]?.log.filter(line => line.startsWith('|move|'));
  assert.ok(moves?.[0]?.startsWith(`|move|${first}`));
});

test("the order of one step of the end of a turn has Showdown's number", () => {
  const snorlax = set('snorlax', 'thickfat', ['protect'], { item: 'leftovers' });
  const pelipper = set('pelipper', 'keeneye', ['protect', 'raindance']);
  const recording = record(
    showdown,
    battle(
      [snorlax, pelipper],
      [snorlax, pelipper],
      ['team 12', 'team 12'],
      ['move 1, move 2', 'move 1, move 2'],
    ),
    source,
  );
  const names = Object.keys(named(recording));
  // Only the two users of Rain Dance can change the weather, and only the first does.
  assert.ok(
    names.some(name => /^t1:p[12]b:raindance:weather-order$/.test(name)),
    names.join('\n'),
  );
  assert.ok(names.includes('t1:end-5:effect-order'), names.join('\n'));
});

test('the order of effects reacting to new terrain is named, and the log follows it', () => {
  const holder = set('snorlax', 'thickfat', ['protect'], { item: 'electricseed' });
  const setter = set('pikachu', 'static', ['protect', 'electricterrain']);
  const recording = record(
    showdown,
    battle(
      [holder, setter],
      [holder, setter],
      ['team 12', 'team 12'],
      ['move 1, move 2', 'move 1, move 2'],
    ),
    source,
  );
  const names = named(recording);
  // Only the first Electric Terrain changes the terrain, so there's one name.
  const terrain = Object.keys(names).filter(name => name.endsWith(':terrain-order'));
  assert.equal(terrain.length, 1, terrain.join('\n'));
  assert.match(terrain[0] ?? '', /^t1:p[12]b:electricterrain:terrain-order$/);
  // Both Electric Seeds react, in the recorded order.
  const seeds = orderIn(names, terrain[0] ?? '').filter(p => p.endsWith('a'));
  const used = recording.steps[2]?.log
    .filter(line => line.startsWith('|-enditem|') && line.endsWith('|Electric Seed'))
    .map(line => line.split('|')[2]?.slice(0, 3));
  assert.deepEqual(used, seeds);
});

test('each change of the weather in one use is named apart', () => {
  // Skill Swap moving Cloud Nine ends it on Drampa, which lets the sun act, then starts it
  // on Oranguru, which suppresses the sun again: the two Castforms react to each, tied.
  const recording = record(
    showdown,
    battle(
      [set('castform', 'forecast', ['sunnyday']), set('oranguru', 'innerfocus', ['skillswap'])],
      [set('castform', 'forecast', ['amnesia']), set('drampa', 'cloudnine', ['calmmind'])],
      ['team 12', 'team 12'],
      ['move 1, move 1 2', 'move 1, move 1'],
    ),
    source,
  );
  const names = named(recording);
  orderIn(names, 't1:p1b:skillswap:weather-order');
  orderIn(names, 't1:p1b:skillswap:change2:weather-order');
  // A name used twice in one step is kept once, and the next is listed "again".
  assert.deepEqual(repeatedNames(recording.steps), []);
  const again = recording.steps.flatMap(step =>
    step.unnamed.map(tie => tie.event).filter(event => event.includes('again')),
  );
  assert.deepEqual(again, []);
});

test("Magician's choice of item is named", () => {
  const thief = set('delphox', 'magician', ['dazzlinggleam', 'heatwave']);
  const holder = (item: string) => set('snorlax', 'thickfat', ['protect', 'rest'], { item });
  const recording = record(
    showdown,
    battle(
      [thief, set('snorlax', 'thickfat', ['rest'])],
      [holder('leftovers'), holder('sitrusberry')],
      ['team 12', 'team 12'],
      ['move 1, move 1', 'move 2, move 2'],
    ),
    source,
  );
  const order = orderIn(named(recording), 't1:p1a:magician:effect-order');
  assert.deepEqual(order.toSorted(), ['p2a', 'p2b']);
});

test('when Encore replaces a move, the target picked for it is named', () => {
  const whimsicott = set('whimsicott', 'prankster', ['encore', 'protect']);
  const snorlax = set('snorlax', 'thickfat', ['protect']);
  const garchomp = set('garchomp', 'roughskin', ['dragonclaw', 'swordsdance']);
  const recording = record(
    showdown,
    battle(
      [whimsicott, snorlax],
      [garchomp, snorlax],
      ['team 12', 'team 12'],
      // Garchomp uses Dragon Claw, then is made to use it again instead of Swords Dance.
      ['move 2, move 1', 'move 1 1, move 1'],
      ['move 1 1, move 1', 'move 2, move 1'],
    ),
    source,
  );
  const value = named(recording)['t2:p2a:dragonclaw:target'];
  assert.ok(value && 'pick' in value);
  const hit = recording.steps[3]?.log.find(line =>
    line.startsWith('|move|p2a: Garchomp|Dragon Claw|'),
  );
  assert.ok(hit?.startsWith(`|move|p2a: Garchomp|Dragon Claw|${value.pick.position}: `), hit);
});

test('the same battle number always gives the same battle', () => {
  assert.deepEqual(randomScenario(showdown, 'M-D', 2), randomScenario(showdown, 'M-D', 2));
});

test('a scenario whose choices make no sense is refused', () => {
  const garchomp = set('garchomp', 'roughskin', ['protect']);
  const team = [garchomp, garchomp];
  const play = (...choices: [string, string][]) =>
    record(showdown, battle(team, team, ...choices), source);
  assert.throws(() => play(['team 12', 'move 1']), /can't choose "move 1"/);
  const oneSided = battle(team, team);
  oneSided.choices = [{ p1: 'team 12' }];
  assert.throws(() => record(showdown, oneSided, source), /asks p1 and p2, not p1/);
});

test('lines about the server are left out of the log', () => {
  const log = [
    '|t:|123',
    '|start',
    '|split|p1',
    '|uhtml|otsrequest|<button>',
    '',
    '|split|p1',
    '|a',
    '|b',
  ];
  assert.deepEqual(battleLines(log), ['|start', '|split|p1', '|a', '|b']);
});

test("a roll's possible results are counted as Showdown counts them", () => {
  assert.equal(possibleResults(), 0);
  assert.equal(possibleResults(16), 16);
  assert.equal(possibleResults(1, 4), 3);
  // Showdown treats a `to` of 0 as not given.
  assert.equal(possibleResults(5, 0), 5);
});
