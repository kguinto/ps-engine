// Traces how a move's accuracy against each target is worked out, step by step, for the
// parity viewer: the move's own accuracy, what abilities, items and conditions make of it,
// and the stages of the user's accuracy and the target's evasion.
//
// Showdown does it in `hitStepAccuracy`, and again before each later hit of a move such as
// Triple Axel, in `hitStepMoveHitLoop`, where the stages come first. In both, the events it
// runs give the values between steps, and the number it gives `randomChance` is what the
// steps have to lead to. A stage's step isn't a call, so it's worked out from the values on
// either side of it.
//
// A move that can't miss and that nothing changes has no steps worth showing, so it isn't kept.

import { asNumber, chains } from './calculation.ts';
import type { Tracing } from './calculation.ts';
import { wrapMethod } from './method-wrap.ts';
import type { CalculationStep, EffectTrace } from './scenario.ts';
import type { Pokemon } from './showdown.ts';

/** What's known so far of one target's accuracy. */
interface Check {
  user: string;
  target: string;
  move: string;
  steps: CalculationStep[];
  /** The stages so far, from the user's accuracy and the target's evasion. */
  stage: number;
  stageEffects: EffectTrace[];
  /** Whether Showdown lets it hit whatever its accuracy is. */
  alwaysHits: boolean;
}

/** A move, as far as its accuracy goes. */
interface Move {
  id: string;
  accuracy: number | true;
  ohko?: unknown;
  alwaysHit?: boolean;
  target: string;
  category: string;
}

/** Moves that skip the last part of the check, as `hitStepAccuracy` has it. */
const alwaysHits = (move: Move, user: Pokemon) =>
  Boolean(move.alwaysHit) ||
  (move.id === 'toxic' && user.types.includes('Poison')) ||
  (move.target === 'self' && move.category === 'Status');

const clamp = (stage: number) => Math.max(-6, Math.min(6, stage));

/** The value a step starts from or ends at: `true` is a move that can't miss. */
const value = (accuracy: unknown) => (accuracy === true ? true : asNumber(accuracy));

/** Traces each accuracy that Showdown works out. */
export function watchAccuracy(tracing: Tracing) {
  const { battle } = tracing;
  /** How deep in events the method that checks accuracy was called, if it's running. */
  let depth: number | null = null;
  let user: Pokemon | null = null;
  let check: Check | null = null;
  /** `ModifyBoost` events since the last check, whose stages the next one may use. */
  let boosts: { of: unknown; stages: Record<string, number>; effects: EffectTrace[] }[] = [];

  const finish = (result: number | true) => {
    if (check) {
      const { user: by, target, move, steps, alwaysHits: skips } = check;
      const from = steps.at(-1)?.to;

      if (result === true && skips && typeof from === 'number') {
        steps.push({
          name: 'always-hits',
          from,
          to: true,
          modifier: null,
          stage: null,
          effects: [],
        });
      }

      const plain = steps.every(step => step.to === true && step.effects.length === 0);

      if (!plain) {
        const trace = { user: by, move, target, result, steps, adds_up: chains(steps, result) };
        tracing.push({ kind: 'accuracy', at: 0, trace });
      }
    }

    check = null;
    boosts = [];
  };

  /** Adds a step for the stages, if the value has changed since the last step. */
  const addStage = (now: unknown) => {
    const from = check?.steps.at(-1)?.to;

    for (const { of, stages, effects } of boosts) {
      if (check) {
        const change = of === user ? (stages['accuracy'] ?? 0) : -(stages['evasion'] ?? 0);
        check.stage = clamp(check.stage + clamp(change));
        check.stageEffects.push(...effects);
      }
    }

    boosts = [];

    if (check && typeof from === 'number' && (from !== now || check.stageEffects.length > 0)) {
      check.steps.push({
        name: 'stage',
        from,
        to: value(now),
        modifier: null,
        stage: check.stage,
        effects: check.stageEffects,
      });
      check.stageEffects = [];
    }
  };

  wrapMethod(battle, 'runEvent', (run, args) => {
    const [event, of, source, effect, relayed] = args as [string, Pokemon, Pokemon, Move, unknown];

    if (depth === null || tracing.depth() !== depth) {
      return run(...args);
    }

    if (event === 'ModifyBoost') {
      const { result, effects } = tracing.collect(() => run(...args));
      boosts.push({ of, stages: { ...(result as Record<string, number>) }, effects });
      return result;
    }

    if (event !== 'ModifyAccuracy' && event !== 'Accuracy') {
      return run(...args);
    }

    // One-hit knockouts skip the first event, so either can be the start.
    if (!check || check.target !== of.getSlot() || event === 'ModifyAccuracy') {
      finish(true);
      check = {
        user: source.getSlot(),
        target: of.getSlot(),
        move: effect.id,
        steps: [
          {
            name: effect.ohko ? 'one-hit' : 'move',
            from: null,
            to: effect.ohko ? value(relayed) : value(effect.accuracy),
            modifier: null,
            stage: null,
            effects: [],
          },
        ],
        stage: 0,
        stageEffects: [],
        alwaysHits: alwaysHits(effect, source),
      };
    }

    addStage(relayed);
    const { result, effects } = tracing.collect(() => run(...args));

    if (result !== relayed || effects.length > 0) {
      const modifier = effects.findLast(e => e.modifier !== null)?.modifier ?? null;
      check.steps.push({
        name: event === 'Accuracy' ? 'final' : 'modifiers',
        from: asNumber(relayed),
        to: value(result),
        modifier,
        stage: null,
        effects,
      });
    }

    if (event === 'Accuracy' && result === true) {
      finish(true);
    }

    return result;
  });

  wrapMethod(battle, 'randomChance', (randomChance, args) => {
    if (check && depth !== null && tracing.depth() === depth && args[1] === 100) {
      finish(args[0] as number);
    }

    return randomChance(...args);
  });

  const watchMethod = (method: string) => {
    wrapMethod(battle.actions, method, (run, args) => {
      const outer = { depth, user, check, boosts };
      depth = tracing.depth();
      user = args[1] as Pokemon;
      check = null;
      boosts = [];

      try {
        const result = run(...args);
        finish(true);
        return result;
      } finally {
        ({ depth, user, check, boosts } = outer);
      }
    });
  };

  watchMethod('hitStepAccuracy');
  watchMethod('hitStepMoveHitLoop');
}
