// Tests the template for Mega Stones, on the newest Showdown that's built: the scenario it
// makes shows the stone staying, and an item that isn't a stone gets none.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { record } from '../src/recorder.ts';
import type { Scenario } from '../src/scenario.ts';
import { megaStoneScenarios } from '../src/templates/mega-stone.ts';
import { showdown } from './showdown.ts';

test('a stone stays with the Pokémon it is for, which then Mega Evolves', () => {
  const { items } = showdown.Dex.mod('champions');
  // Floettite's holder is a forme, and Showdown decides about it differently.
  const wanted = ['floettite', 'leftovers', 'venusaurite'].map(id => items.get(id));
  const scenarios = megaStoneScenarios(showdown, 'M-D', wanted);
  assert.deepEqual(
    [...scenarios.keys()],
    ['floettite-cannot-be-knocked-off', 'venusaurite-cannot-be-knocked-off'],
  );

  for (const scenario of scenarios.values()) {
    const { steps } = record(showdown, scenario, { showdown: '', scenario: '' });
    const log = steps.flatMap(step => step.log);
    assert.ok(scenario.expect.every(text => log.some(line => line.includes(text))));
    assert.ok(!log.some(line => line.startsWith('|-enditem')));
  }

  // From another Pokémon, it's taken, and so it can't Mega Evolve.
  const venusaurite = scenarios.get('venusaurite-cannot-be-knocked-off') as Scenario;
  const other = structuredClone(venusaurite);
  Object.assign(other.players[0].team[0] as object, { species: 'snorlax', ability: 'immunity' });
  other.choices.pop();
  const { steps } = record(showdown, other, { showdown: '', scenario: '' });
  assert.ok(steps.flatMap(step => step.log).some(line => line.startsWith('|-enditem|p1a')));
});
