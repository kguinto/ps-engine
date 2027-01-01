// Tests how tie-values.ts writes a holder that's off the field. Showdown sorts the handlers of
// a Future Sight's user that has switched out with the rest of the hit's, so a roll's value
// must leave it out rather than give it its place on the bench, such as `p2c`, which the
// engine can't read as a position. Made-up Pokémon and handlers stand in for Showdown's.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { describe, effectOrder, positioned, positionOf } from '../src/tie-values.ts';
import type { Handler } from '../src/showdown.ts';

/** A side with Pokémon in its two slots on the field, `a` and `b`, and one on the bench. */
function side(id: string) {
  const s = { id, active: [] as object[] };
  const at = (position: number) => ({
    side: s,
    position,
    getSlot: () => `${id}${'abc'.charAt(position)}`,
  });
  const team = { a: at(0), b: at(1), bench: at(2) };
  s.active.push(team.a, team.b);
  return team;
}

const p1 = side('p1');
const p2 = side('p2');

/** A handler for an effect held by a Pokémon. */
const handler = (holder: object, effect: string) =>
  ({ effect: { id: effect, name: effect }, effectHolder: holder }) as unknown as Handler;

test('a Pokémon on the bench has no position', () => {
  assert.equal(positionOf(p2.b), 'p2b');
  assert.equal(positionOf(p2.bench), null);
});

test("an untied handler of a Pokémon off the field is left out of the roll's value", () => {
  const list = [
    handler(p1.b, 'fairyaura'),
    handler(p2.b, 'fairyaura'),
    handler(p2.bench, 'miracleseed'),
  ];
  const named = positioned(list, [[0, 2]]);
  assert.deepEqual(effectOrder(named ?? []), {
    effect_order: [
      ['p1b', 'fairyaura'],
      ['p2b', 'fairyaura'],
    ],
  });
});

test('a tie with a handler of a Pokémon off the field has no name, and says where it is', () => {
  const list = [handler(p1.a, 'payapaberry'), handler(p2.bench, 'lifeorb')];
  assert.equal(positioned(list, [[0, 2]]), null);
  assert.deepEqual(list.map(describe), ['p1a payapaberry', 'p2 off-field lifeorb']);
});
