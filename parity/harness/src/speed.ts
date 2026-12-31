// Traces how a Pokémon's speed is worked out, step by step, for the parity viewer: its
// stat, its stage, what abilities, items and conditions make of it, and Trick Room.
//
// Showdown works out every speed many times a turn, usually to the same result. Only one that
// differs from that Pokémon's last is kept, so the timeline shows when a speed changed and
// why. A speed that a move reads for its power, such as Gyro Ball, isn't this one: it calls
// `getStat` itself.

import { asNumber, chains } from './calculation.ts';
import type { Tracing } from './calculation.ts';
import { wrapMethod } from './method-wrap.ts';
import type { CalculationStep, EffectTrace } from './scenario.ts';
import type { Pokemon } from './showdown.ts';

/** Traces each Pokémon's speed when it changes. */
export function watchSpeed(tracing: Tracing) {
  const { battle } = tracing;
  /** The speed being worked out, if any: only one is at a time. */
  let frame: { depth: number; steps: CalculationStep[] } | null = null;
  let stage: { value: number; effects: EffectTrace[] } | null = null;

  wrapMethod(battle, 'runEvent', (run, args) => {
    const [event, , , , relayed] = args as [string, unknown, unknown, unknown, unknown];

    if (!frame || tracing.depth() !== frame.depth) {
      return run(...args);
    }

    if (event === 'ModifyBoost') {
      const { result, effects } = tracing.collect(() => run(...args));
      stage = { value: (result as Record<string, number>)['spe'] ?? 0, effects };
      return result;
    }

    if (event !== 'ModifySpe') {
      return run(...args);
    }

    const { result, effects } = tracing.collect(() => run(...args));
    const { steps } = frame;
    const staged = asNumber(relayed);

    if (stage && (stage.value !== 0 || stage.effects.length > 0)) {
      steps.push({
        name: 'stage',
        from: steps.at(-1)?.to as number,
        to: staged,
        modifier: null,
        stage: stage.value,
        effects: stage.effects,
      });
    }

    if (result !== relayed || effects.length > 0) {
      const modifier = effects.findLast(e => e.modifier !== null)?.modifier ?? null;
      steps.push({
        name: 'modifiers',
        from: staged,
        to: asNumber(result),
        modifier,
        stage: null,
        effects,
      });
    }

    return result;
  });

  const last = new Map<Pokemon, string>();

  const watchPokemon = (pokemon: Pokemon) => {
    wrapMethod(pokemon, 'getActionSpeed', (getActionSpeed, args) => {
      const outer = frame;
      const steps: CalculationStep[] = [
        {
          name: 'stat',
          from: null,
          to: pokemon.storedStats['spe'] ?? null,
          modifier: null,
          stage: null,
          effects: [],
        },
      ];
      frame = { depth: tracing.depth(), steps };
      stage = null;
      let result;

      try {
        result = getActionSpeed(...args) as number;
      } finally {
        frame = outer;
      }

      const before = steps.at(-1)?.to as number;

      if (battle.field.pseudoWeather['trickroom']) {
        steps.push({
          name: 'trick-room',
          from: before,
          to: before === 0 ? 0 : -before,
          modifier: null,
          stage: null,
          effects: [],
        });
      }

      const text = JSON.stringify(steps);

      if (pokemon.isActive && last.get(pokemon) !== text) {
        last.set(pokemon, text);
        tracing.push({
          kind: 'speed',
          at: 0,
          trace: { who: pokemon.getSlot(), result, steps, adds_up: chains(steps, result) },
        });
      }

      return result;
    });
  };

  battle.sides.flatMap(side => side.pokemon).forEach(watchPokemon);
}
