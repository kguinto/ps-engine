// Takes the number Showdown gave each effect state as it was made: its `effectOrder`.
//
// Showdown numbers a state from one count for the whole battle when the state has an id
// and a target that's on the field (`initEffectState`), and gives the others 0. It uses
// the numbers to break some ties, such as between entry hazards, so the engine has to
// hand out the same ones. These are compared after each step, as the rest of a snapshot
// is, but only once the rest matches: a missing condition is clearer than its number.
//
// A Pokémon's status, ability and item always have a state, even when it has no status
// or item, so each has a number. Weather and terrain always have one too.

import type { EffectOrders, Ordered } from './scenario.ts';
import type { Battle, EffectState, Pokemon } from './showdown.ts';

const ordered = (effects: Record<string, EffectState>): Ordered =>
  Object.fromEntries(Object.entries(effects).map(([id, state]) => [id, state.effectOrder]));

const pokemon = (p: Pokemon) => ({
  status: p.statusState.effectOrder,
  ability: p.abilityState.effectOrder,
  item: p.itemState.effectOrder,
  volatiles: ordered(p.volatiles),
});

/** The numbers, laid out as `snapshot` lays out the rest of the state. `teams` holds each
 * side's Pokémon in the order they were entered. */
export function effectOrders(battle: Battle, teams: Pokemon[][]): EffectOrders {
  const { field } = battle;
  return {
    weather: field.weatherState.effectOrder,
    terrain: field.terrainState.effectOrder,
    field: ordered(field.pseudoWeather),
    sides: battle.sides.map((side, i) => ({
      conditions: ordered(side.sideConditions),
      slots: side.slotConditions.map(ordered),
      pokemon: (teams[i] ?? []).map(p => (side.pokemon.includes(p) ? pokemon(p) : null)),
    })),
  };
}
