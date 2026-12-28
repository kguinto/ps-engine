// Traces Showdown's damage calculations, step by step, for the parity viewer: from the
// critical-hit stage and base power, through the attack and defense stats, to each
// multiplier on the damage and the effects that changed it.
//
// Most steps are calls that can be wrapped: `getDamage` starts a calculation, and its
// events (`BasePower`, `ModifyDamage` and so on), `battle.modify`, `randomizer` and
// `runEffectiveness` each make a step. Only calls the calculation makes itself count,
// not those of events it runs. A few steps happen inside the Champions
// `modifyDamage` without a call to see: adding 2, the critical hit, and type
// effectiveness doubling or halving. Those are worked out from the values going in
// and out of the calls on either side, so a change to that function in Showdown could
// name a step wrongly. `addsUp` catches that: every calculation's steps have to lead
// from one to the next, to the damage `getDamage` gave.

import { wrapMethod } from './method-wrap.ts';
import type { CalculationStep, EffectTrace } from './scenario.ts';
import type { Pokemon } from './showdown.ts';
import { asNumber, in4096 } from './calculation.ts';
import type { Tracing } from './calculation.ts';

/** Events the calculation runs, and the step each makes. */
const DAMAGE_EVENTS: Record<string, string> = {
  ModifyCritRatio: 'crit-stage',
  BasePower: 'base-power',
  ModifyAtk: 'attack',
  ModifySpA: 'attack',
  ModifyDef: 'defense',
  ModifySpD: 'defense',
  WeatherModifyDamage: 'weather',
  ModifySTAB: 'stab',
  ModifyDamage: 'final',
};

/** `battle.modify` calls the calculation makes itself, by the step before them. */
const MODIFY_AFTER: Record<string, string> = {
  'add-2': 'spread',
  stab: 'stab',
  type: 'burn',
  final: 'protect',
};

/** A damage calculation in progress. */
interface Frame {
  /** How deep in events `getDamage` was called. */
  depth: number;
  user: string;
  move: string;
  target: string;
  steps: CalculationStep[];
  /** A step whose value out is only known from what goes into the next one. */
  pending: CalculationStep | null;
  /** The last step that `battle.modify` calls can follow. */
  after: string | null;
  /** The same-type bonus, from its event, until the bonus is applied. */
  stab: { modifier: number | null; effects: EffectTrace[] } | null;
}

/** A step with only a value in and out. */
const plain = (
  name: string,
  from: number | null,
  to: number | boolean | null,
): CalculationStep => ({
  name,
  from,
  to,
  modifier: null,
  stage: null,
  effects: [],
});

/** Gives a step waiting for its value the value going into the next one. */
function fill(frame: Frame, value: number | null) {
  const { pending } = frame;

  if (pending) {
    pending.to = value;
    Object.assign(frame, { pending: null });
  }
}

/** Whether each step of the damage itself starts where the one before ended, and the
 * last ends at the result. Every step after the base damage has to say what went in,
 * so one that lost track of it doesn't pass unnoticed. */
export function addsUp(steps: CalculationStep[], result: number | boolean | null): boolean {
  const start = steps.findIndex(s => s.name === 'base-damage');

  if (start < 0 || typeof result !== 'number') {
    return true;
  }

  const chain = steps.slice(start);

  for (let i = 1; i < chain.length; i += 1) {
    const { from } = chain[i] as CalculationStep;

    if (from === null || from !== (chain[i - 1] as CalculationStep).to) {
      return false;
    }
  }

  return chain.at(-1)?.to === result;
}

/**
 * Traces every damage calculation in a battle, adding each as an event where it ends.
 *
 * @remarks
 * Its `runEvent` wrapper has to go around the main tracer's, so that it sees how deep
 * in events the call was made from, before the main tracer counts the event itself.
 */
export function watchDamage(tracing: Tracing) {
  const { battle } = tracing;
  const frames: Frame[] = [];

  /** The calculation in progress, if this call was made by it rather than by an event. */
  const direct = () => {
    const frame = frames.at(-1);
    return frame && tracing.depth() === frame.depth ? frame : undefined;
  };

  wrapMethod(battle, 'runEvent', (run, args) => {
    const [event, , , , relayed] = args as [string, unknown, unknown, unknown, unknown];
    const frame = direct();
    const name = DAMAGE_EVENTS[event];

    if (!frame || !name) {
      return run(...args);
    }

    const { result, effects } = tracing.collect(() => run(...args));
    const last = effects.findLast(e => e.modifier !== null);

    if (name === 'stab') {
      // The bonus is applied by the `battle.modify` call that follows.
      frame.stab = {
        modifier: asNumber(result) === null ? null : in4096(result as number),
        effects,
      };
      frame.after = 'stab';
      return result;
    }

    fill(frame, asNumber(relayed));
    frame.steps.push({
      name,
      from: asNumber(relayed),
      to: typeof result === 'boolean' ? result : asNumber(result),
      modifier: last ? last.modifier : null,
      stage: null,
      effects,
    });
    frame.after = name;
    return result;
  });

  const actions = battle.actions as object;
  wrapMethod(actions, 'getDamage', (getDamage, args) => {
    const [user, target, move] = args as [
      Pokemon,
      Pokemon & { getMoveHitData(m: unknown): { crit?: boolean } },
      unknown,
    ];
    const frame: Frame = {
      depth: tracing.depth(),
      user: user.getSlot(),
      move: typeof move === 'object' && move !== null ? (move as { id: string }).id : String(move),
      target: target.getSlot(),
      steps: [],
      pending: null,
      after: null,
      stab: null,
    };
    frames.push(frame);
    let result;

    try {
      result = getDamage(...args);
    } finally {
      frames.pop();
    }

    // A move that doesn't do damage, such as Nasty Plot, gives nothing.
    if (result !== undefined) {
      const crit = Boolean(target.getMoveHitData(move)?.crit);
      end(tracing, frame, result as number | boolean | null, crit);
    }

    return result;
  });

  wrapMethod(actions, 'modifyDamage', (modifyDamage, args) => {
    const frame = direct();

    if (frame) {
      const base = args[0] as number;
      frame.steps.push(plain('base-damage', null, base), plain('add-2', base, base + 2));
      frame.after = 'add-2';
    }

    return modifyDamage(...args);
  });

  wrapMethod(battle, 'modify', (modify, args) => {
    const result = modify(...args) as number;
    const frame = direct();
    const name = frame?.after ? MODIFY_AFTER[frame.after] : undefined;

    if (frame && name) {
      const [value, numerator, denominator = 1] = args as [number, number | number[], number?];
      const [n, d] = Array.isArray(numerator)
        ? (numerator as [number, number])
        : [numerator, denominator];
      fill(frame, value);
      const stab = name === 'stab' ? frame.stab : null;
      frame.steps.push({
        name,
        from: value,
        to: result,
        modifier: stab ? stab.modifier : Math.trunc((n * 4096) / d),
        stage: null,
        effects: stab ? stab.effects : [],
      });
      frame.after = null;
    }

    return result;
  });

  wrapMethod(battle, 'randomizer', (randomizer, args) => {
    const result = randomizer(...args) as number;
    const frame = direct();

    if (frame) {
      const input = args[0] as number;
      const last = frame.steps.at(-1);

      // The critical hit multiplies without a call to see, between the weather and here.
      if (last && last.to !== input) {
        frame.steps.push(plain('crit', asNumber(last.to), input));
      }

      frame.steps.push(plain('random', input, result));
      frame.after = 'random';
    }

    return result;
  });

  for (const side of battle.sides) {
    for (const pokemon of side.pokemon) {
      watchPokemon(pokemon, direct);
    }
  }
}

/** Traces the steps of a calculation that a Pokémon's own methods make. */
function watchPokemon(pokemon: Pokemon, direct: () => Frame | undefined) {
  wrapMethod(pokemon, 'calculateStat', (calculate, args) => {
    const result = calculate(...args) as number;
    const frame = direct();

    if (frame) {
      const [stat, stage] = args as [string, number];
      const attacked = frame.steps.some(s => s.name === 'attack-stat');
      const from = pokemon.storedStats[stat] ?? null;
      frame.steps.push({
        ...plain(attacked ? 'defense-stat' : 'attack-stat', from, result),
        stage,
      });
    }

    return result;
  });

  wrapMethod(pokemon, 'runEffectiveness', (run, args) => {
    const result = run(...args) as number;
    const frame = direct();

    if (frame && frame.steps.some(s => s.name === 'random')) {
      // How much it changes is only seen in what goes into the next step.
      const step = { ...plain('type', asNumber(frame.steps.at(-1)?.to), null), stage: result };
      frame.steps.push(step);
      frame.pending = step;
      frame.after = 'type';
    }

    return result;
  });
}

/** Finishes a calculation and adds it as an event. */
function end(tracing: Tracing, frame: Frame, result: number | boolean | null, crit: boolean) {
  fill(frame, asNumber(result));
  const last = frame.steps.at(-1);
  const damaged = frame.steps.some(s => s.name === 'base-damage');

  // At least 1, and Showdown's 16-bit truncation.
  if (typeof result === 'number' && last && last.to !== result && damaged) {
    frame.steps.push(plain('minimum', asNumber(last.to), result));
  }

  tracing.push({
    kind: 'damage',
    at: 0,
    trace: {
      user: frame.user,
      move: frame.move,
      target: frame.target,
      result,
      crit,
      steps: frame.steps,
      adds_up: addsUp(frame.steps, result),
    },
  });
}
