// Tests which end-of-turn handlers end-of-turn-ties.ts names. A Pokémon that fainted during
// the turn keeps its slot until the end of it, and Showdown sorts its handlers with the rest
// but never runs them, unless they're a slot condition's. Few battles have a fainted
// Pokémon with handlers in a tied step, so made-up lists of handlers are run through the
// sorting here, without Showdown.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { endOfTurnSorting } from '../src/end-of-turn-ties.ts';
import { Moments } from '../src/moments.ts';
import { NamedRolls } from '../src/named-rolls.ts';
import type { Battle, Handler } from '../src/showdown.ts';

/** A Pokémon in a slot on the field, as far as the sorting looks at one. */
function onField(slot: string, fainted: boolean) {
  const pokemon = { getSlot: () => slot, fainted, position: 0, side: { active: [] as object[] } };
  pokemon.side.active[0] = pokemon;
  return pokemon;
}

/** A handler for an effect held by the Pokémon in a slot, at Grassy Terrain's step. */
const handler = (slot: string, effect: string, fainted = false, isSlotCondition = false) => ({
  effect: { id: effect, name: effect, effectType: 'Condition' },
  effectHolder: onField(slot, fainted),
  order: 5,
  state: { effectOrder: 0, isSlotCondition },
});

/** Sorts `list` as if Showdown had found these groups in it tied, and returns the names. */
function sort(list: Handler[], groups: [number, number][]) {
  const battle = { turn: 1 } as Battle;
  const moments = new Moments(battle);
  const rolls = new NamedRolls(battle);
  const sorting = endOfTurnSorting(moments, rolls);
  sorting.prepare?.(list);

  for (const [start, end] of groups) {
    sorting.tie(list, start, end, groups);
  }

  return { moments, ...rolls.take() };
}

test("a fainted Pokémon's handlers are left out, so the value is an order", () => {
  const list = [
    handler('p1b', 'grassyterrain', true),
    handler('p1b', 'leftovers', true),
    handler('p1a', 'grassyterrain'),
    handler('p2b', 'grassyterrain'),
    handler('p2a', 'grassyterrain'),
  ];
  const { named, unnamed } = sort(list, [[2, 4]]);
  assert.deepEqual(named, { 't1:end-5:effect-order': { order: ['p1a', 'p2b', 'p2a'] } });
  assert.deepEqual(unnamed, []);
});

test("a fainted Pokémon's slot condition is still named, since it runs", () => {
  const list = [handler('p1a', 'wish', true, true), handler('p2a', 'grassyterrain')];
  const { named } = sort(list, [[0, 2]]);
  assert.deepEqual(named, { 't1:end-5:effect-order': { order: ['p1a', 'p2a'] } });
});

test('a group tied only with a fainted Pokémon names nothing, but its step is counted', () => {
  const list = [
    handler('p1b', 'grassyterrain', true),
    handler('p2b', 'grassyterrain'),
    handler('p2a', 'grassyterrain'),
  ];
  const { moments, named, unnamed } = sort(list, [[0, 2]]);
  assert.deepEqual(named, {});
  assert.deepEqual(unnamed, []);
  assert.equal(moments.numbered('end-5', 'effect-order'), 'end-5#2:effect-order');
});

test('a step with only fainted Pokémon in it is not counted', () => {
  const list = [handler('p1b', 'grassyterrain', true), handler('p1b', 'leftovers', true)];
  const { moments, named } = sort(list, []);
  assert.deepEqual(named, {});
  assert.equal(moments.numbered('end-5', 'effect-order'), 'end-5:effect-order');
});
