// Takes the parts of Showdown's state that are compared with the engine's.
//
// The log doesn't show everything: how many turns an effect has left, PP, or the
// speed Showdown last worked out for each Pokémon. A snapshot after each decision
// catches mistakes there. It holds the field, each side's conditions, and each
// Pokémon's HP, status, item, ability, types, stats, stat changes, volatile effects
// and moves, who Illusion disguises it as, on the field or off it (as its place in
// its team), and the number each effect's state was given as it started
// (`effect-orders.ts`).
//
// Pokémon are listed in the order their team was entered, because Showdown reorders
// them. One that wasn't brought to the battle is null.

import { effectOrders } from './effect-orders.ts';
import type { PokemonSnapshot, Snapshot, Timed } from './scenario.ts';
import type { Battle, EffectState, Pokemon } from './showdown.ts';

const duration = (state: EffectState | undefined) => state?.duration ?? null;

const timed = (effects: Record<string, EffectState>): Timed =>
  Object.fromEntries(Object.entries(effects).map(([id, state]) => [id, duration(state)]));

/** `team` is its side's Pokémon in the order they were entered. */
function pokemon(p: Pokemon, team: Pokemon[]): PokemonSnapshot {
  const snap: PokemonSnapshot = {
    species: p.species.id,
    position: p.isActive ? p.getSlot() : null,
    hp: p.hp,
    maxhp: p.maxhp,
    status: p.status || null,
    item: p.item || null,
    ability: p.ability,
    types: [...p.types],
    stats: { ...p.storedStats },
    boosts: Object.fromEntries(Object.entries(p.boosts).filter(([, stage]) => stage !== 0)),
    speed: p.speed,
    volatiles: timed(p.volatiles),
    moves: p.moveSlots.map(m => [m.id, m.pp, m.maxpp]),
  };

  if (p.illusion) {
    const place = team.indexOf(p.illusion);

    if (place < 0) {
      throw new Error(`${p.species.id} is disguised as a Pokémon not in its team`);
    }

    snap.illusion = place;
  }

  return snap;
}

/** `teams` holds each side's Pokémon in the order they were entered, because
 * Showdown reorders them. */
export function snapshot(battle: Battle, teams: Pokemon[][]): Snapshot {
  const { field } = battle;
  return {
    turn: battle.turn,
    weather: field.weather ? { [field.weather]: duration(field.weatherState) } : {},
    terrain: field.terrain ? { [field.terrain]: duration(field.terrainState) } : {},
    field: timed(field.pseudoWeather),
    sides: battle.sides.map((side, i) => ({
      conditions: Object.fromEntries(
        Object.entries(side.sideConditions).map(([id, state]) => [
          id,
          { duration: duration(state), layers: state.layers ?? null },
        ]),
      ),
      slots: side.slotConditions.map(timed),
      pokemon: (teams[i] ?? []).map(p =>
        side.pokemon.includes(p) ? pokemon(p, teams[i] ?? []) : null,
      ),
    })),
    orders: effectOrders(battle, teams),
  };
}
