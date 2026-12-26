// Watches one battle's random results and says, for each, whose roll it was, which question it
// answered, what the answer was and what else it could have been. `measure.ts` collects them, so
// that coverage can say which ways each roll has gone in a scenario.
//
// Showdown draws every number through `Battle.randomChance`, `Battle.random` or `Battle.sample`,
// apart from speed ties, which shuffle. Those three are wrapped, rather than the generator, so
// that the answer is the call's meaning: the boolean, the value, the item. What's possible comes
// from the call's arguments, never from a list kept by hand: `randomChance(n, d)` can give true
// and false, unless `n` is 0 or at least `d`; `random(m, n)` each value in its range; `sample` each
// item in its list. So a roll that a scenario forces, such as a move that can't miss, shows
// nothing missing.
//
// Whose roll it is, and the question, come from where the number is drawn:
// - **The engine's rolls** are drawn in a few of Showdown's methods, which are wrapped to say what
//   they ask: `hitStepAccuracy` asks `accuracy`, `getDamage` asks `crit`, `randomizer` asks
//   `damage`, and so on. They count once for the whole engine, not for each move, because the code
//   that reacts to them is the engine's and is the same for every move. A move's own reaction,
//   such as High Jump Kick's crash, is its own code, which code coverage already counts.
// - **A move's data rolls**: a move with no function of its own, such as Thunderbolt, has nothing
//   but its data to test, so the engine's rolls that its data makes count for it too: its
//   accuracy, crits, number of hits, each of its own side effects' chances, and who Roar drags
//   in. Not the damage roll, which is the same for every move, nor a side effect that something
//   else adds, such as King's Rock's flinch, nor a switch that something else forces, such as
//   Red Card's. It's tested in full only once each has gone every way it can. A move with
//   functions doesn't get them, for now, so that adding them can't take any of these away from
//   what's already tested in full.
// - **An effect's rolls** are drawn while its handler runs, which `effect-calls.ts` watches,
//   naming the effect as coverage does. The question comes from `HANDLER_ROLLS` in
//   `handler-rolls.ts`, a table of effect to question built from reading Showdown's Champions
//   code.
//
// The innermost of these wins: a draw in Static's handler during a move's hit is Static's.
//
// Some numbers aren't answers until Showdown does something with them. A side effect draws
// `random(100)` and compares it with its chance, so the answer is whether it's below the chance.
// Loaded Dice's `5 - random(2)` gives a number of hits, and the damage roll's `random(16)` takes 0
// to 15 from 100. Each of these says how it turns the number into the answer, and what's possible
// is worked out the same way, from every number the call could draw.
//
// Not counted: speed ties, and the random targets and the like that `names.ts` names, which are
// passed to the engine by name rather than drawn in order. A draw that matches no question is an
// error naming the effect and how it drew, never counted under a made-up question.
//
// Nothing in Showdown is changed: only one battle's methods are wrapped.

import type { Traced } from './calculation.ts';
import { wrap } from './calculation.ts';
import { watchEffects } from './effect-calls.ts';
import { HANDLER_ROLLS } from './handler-rolls.ts';
import type { At } from './handler-rolls.ts';
import type { Names } from './names.ts';
import type { Battle, Pokemon } from './showdown.ts';

/** An answer to a roll's question: a yes or no, a number, or an id or position. */
export type Answer = boolean | number | string;

/** One random result, as an answer to one of an effect's questions. */
export interface Outcome {
  /** Such as `item:focusband`, or {@link ENGINE} for the battle engine's own rolls. */
  effect: string;
  /** As written in a roll's name, such as `turns`. */
  question: string;
  answer: Answer;
  /** Every answer the call could have given, this one included. */
  possible: Answer[];
}

/** The name the battle engine's own rolls are counted under. */
export const ENGINE = 'engine';

/** How a number was asked for. */
export interface Call {
  kind: 'chance' | 'random' | 'sample';
  args: unknown[];
  /** Whether a number was drawn, and if so, whether names.ts counts it as a roll. */
  drawn: 'roll' | 'other' | null;
}

/** A question, and how to turn the call's result into its answer if it isn't the answer itself. */
export interface Asked {
  question: string;
  answer?: (result: unknown) => Answer;
  /** For the battle engine's rolls, whether the active move's data makes it. Yes if left out. */
  ofMove?: boolean;
}

/** Who is drawing a number now, and what they're asking. */
interface Asker {
  effect: string;
  ask(call: Call): Asked | string | undefined;
  /** The engine method or the handler's event that's drawing, for errors. */
  where: string;
}

/**
 * A Pokémon as an answer: its position's letter if it's in one, fainted or not, such as `b`, or
 * its place in the team, such as `team 3`. Not its side, which belongs to whoever rolls: Trace
 * copying the left foe is the same outcome whichever side it's on.
 */
function pokemonAnswer(pokemon: Pokemon): string {
  return pokemon.position < pokemon.side.active.length
    ? pokemon.getSlot().slice(-1)
    : `team ${pokemon.position + 1}`;
}

/** An answer from something Showdown chose: a Pokémon, an id, or the thing itself. */
function asAnswer(value: unknown): Answer {
  if (typeof value === 'boolean' || typeof value === 'number' || typeof value === 'string') {
    return value;
  }

  if (value && typeof value === 'object') {
    if ('getSlot' in value) {
      return pokemonAnswer(value as Pokemon);
    }

    if ('id' in value && typeof value.id === 'string') {
      return value.id;
    }
  }

  throw new Error(`can't write ${JSON.stringify(value)} as an answer`);
}

/** Whether a side effect with this chance happens, given `random(100)`. */
const below = (chance: number | undefined) => (roll: unknown) =>
  chance === undefined || (roll as number) < chance;

/** Statuses a side effect can give, which are questions of their own. */
const STATUSES = new Set(['brn', 'psn', 'tox', 'par', 'frz']);

/** Volatile conditions a side effect can give, which are questions of their own. */
const VOLATILES = new Set(['flinch', 'confusion']);

/** The stats that `all-up` raises. */
const ALL_UP = ['atk', 'def', 'spa', 'spd', 'spe'];

/** What a side effect is asked as, from its data: what it does, or `effect` for anything else. */
export function sideEffectQuestion(effect: {
  status?: string;
  volatileStatus?: string;
  boosts?: Record<string, number>;
  self?: { boosts?: Record<string, number> };
}): string {
  if (effect.status && STATUSES.has(effect.status)) {
    return effect.status;
  }

  if (effect.volatileStatus && VOLATILES.has(effect.volatileStatus)) {
    return effect.volatileStatus;
  }

  const boosts = Object.entries(effect.boosts ?? effect.self?.boosts ?? {});

  if (boosts.length === 1) {
    const [[stat, by]] = boosts as [[string, number]];
    return `${stat}-${by > 0 ? 'up' : 'down'}`;
  }

  if (
    boosts.length === ALL_UP.length &&
    boosts.every(([stat, by]) => ALL_UP.includes(stat) && by > 0)
  ) {
    return 'all-up';
  }

  return 'effect';
}

/** Every answer a call could give, through `answer` if the result isn't the answer itself. */
export function possibleAnswers(call: Call, answer: (result: unknown) => Answer): Answer[] {
  const { kind, args } = call;
  let results: unknown[];

  if (kind === 'chance') {
    const [n, d] = args as [number, number];
    results = [n > 0 ? [true] : [], n < d ? [false] : []].flat();
  } else if (kind === 'sample') {
    results = [...(args[0] as unknown[])];
  } else {
    const [from, to] = (args as (number | undefined)[]).map(a =>
      a === undefined ? a : Math.floor(a),
    );

    // As Showdown reads them: `random(n)` is 0 to n - 1, `random(m, n)` m to n - 1.
    if (from === undefined) {
      throw new Error('random() with no range has no answers to count');
    }

    const [low, high] = to ? [from, to] : [0, from];
    results = Array.from({ length: high - low }, (_, i) => low + i);
  }

  const answers = results.map(answer);
  return [...new Set(answers)];
}

/**
 * What a draw in a move's hit loop asks: `accuracy` for Triple Axel and Population Bomb, which
 * check it for each hit, or `hits`. Loaded Dice draws `5 - random(2)` for 4 or 5 hits rather than
 * 2 or 3, and `10 - random(7)` for 4 to 10 rather than 10, so its answer is worked out the same way.
 */
export function hitLoopQuestion(call: Call): Asked | string | undefined {
  if (call.kind === 'chance') {
    return 'accuracy';
  }

  if (call.kind === 'sample') {
    return 'hits';
  }

  const [from, to] = call.args as [number, number | undefined];

  if (to !== undefined) {
    return 'hits';
  }

  if (from === 2) {
    return { question: 'hits', answer: r => 5 - (r as number) };
  }

  return from === 7 ? { question: 'hits', answer: r => 10 - (r as number) } : undefined;
}

/** An item of a list being sampled, for an error, or `…` if it isn't an answer. */
function showItem(value: unknown): string {
  // Such as Forewarn's move and user, which mustn't hide the error being written.
  try {
    return String(asAnswer(value));
  } catch {
    return '…';
  }
}

/** A way to ask for a number, with its arguments. */
const describeCall = ({ kind, args }: Call) => {
  const shown = args.map(a => (Array.isArray(a) ? `[${a.map(showItem).join(', ')}]` : String(a)));
  return `${kind === 'chance' ? 'randomChance' : kind}(${shown.join(', ')})`;
};

/**
 * Watches a battle's rolls, calling `seen` with each one's outcome. Throws for a roll it can't
 * attribute.
 *
 * @param names - the battle's namer, which says which numbers are ties and targets
 * @param dataRolls - the moves whose data rolls count for them too, such as `move:thunderbolt`
 */
export function watchOutcomes(
  battle: Battle,
  names: Names,
  dataRolls: ReadonlySet<string>,
  seen: (outcome: Outcome) => void,
) {
  const askers: Asker[] = [];
  const calls: Call[] = [];

  /** Runs `run` with `asker` as whoever is asking. */
  const asking = <T>(asker: Asker, run: () => T): T => {
    askers.push(asker);

    try {
      return run();
    } finally {
      askers.pop();
    }
  };

  const attribute = (call: Call, result: unknown) => {
    const asker = askers.at(-1);
    const asked = asker?.ask(call);

    if (!asker || asked === undefined) {
      const who = asker ? `${asker.effect} (${asker.where})` : 'nothing';
      throw new Error(`a roll with no question: ${describeCall(call)} in ${who}`);
    }

    const {
      question,
      answer = asAnswer,
      ofMove = true,
    } = typeof asked === 'string' ? { question: asked } : asked;
    const outcome = {
      effect: asker.effect,
      question,
      answer: answer(result),
      possible: possibleAnswers(call, answer),
    };
    seen(outcome);
    const move = battle.activeMove && `move:${battle.activeMove.id}`;

    if (asker.effect === ENGINE && ofMove && move && dataRolls.has(move)) {
      seen({ ...outcome, effect: move });
    }
  };

  const { prng } = battle;
  wrap(prng, 'random', (random, args) => {
    const call = calls.at(-1);
    const result = random(...args);

    if (call) {
      // Only the outermost number counts: `sample` and `randomChance` draw with `random`.
      call.drawn ??= names.source === 'roll' ? 'roll' : 'other';
    } else if (names.source === 'roll') {
      throw new Error('Showdown drew a number without randomChance, random or sample');
    }

    return result;
  });

  const KINDS = { randomChance: 'chance', random: 'random', sample: 'sample' } as const;

  for (const [method, kind] of Object.entries(KINDS)) {
    wrap(battle, method, (run, args) => {
      const call: Call = { kind, args, drawn: null };
      calls.push(call);
      let result;

      try {
        result = run(...args);
      } finally {
        calls.pop();
      }

      // No number is drawn when a test forces the result, and ties and targets don't count.
      if (call.drawn === 'roll') {
        attribute(call, result);
      }

      return result;
    });
  }

  const engine = (where: string, ask: Asker['ask']) => (run: () => unknown) =>
    asking({ effect: ENGINE, ask, where }, run);

  const engineMethod = (owner: object, method: string, ask: Asker['ask']) => {
    wrap(owner, method, (run, args) => engine(method, ask)(() => run(...args)));
  };

  const { actions } = battle;

  engineMethod(actions, 'hitStepAccuracy', call =>
    call.kind === 'chance' ? 'accuracy' : undefined,
  );

  engineMethod(actions, 'hitStepMoveHitLoop', hitLoopQuestion);

  engineMethod(actions, 'getDamage', call => (call.kind === 'chance' ? 'crit' : undefined));

  // Confusion's damage to its own Pokémon too: it's the same roll.
  engineMethod(battle, 'randomizer', call =>
    call.kind === 'random' && call.args[0] === 16
      ? { question: 'damage', answer: r => 100 - (r as number), ofMove: false }
      : undefined,
  );

  // Roar, Whirlwind, Dragon Tail and Circle Throw.
  engineMethod(battle, 'getRandomSwitchable', call =>
    call.kind === 'sample'
      ? { question: 'dragged-in', ofMove: Boolean(battle.activeMove?.forceSwitch) }
      : undefined,
  );

  type Secondary = Parameters<typeof sideEffectQuestion>[0] & { chance?: number };

  // A move's side effects: one `random(100)` for each, in the list that `ModifySecondaries`
  // gives, which can take some away. Something else can add one, as King's Rock does, after the
  // move's own, and the move's own data tells them apart. Not by their chance, which Serene Grace
  // doubles.
  const withoutChance = ({ chance: _chance, ...rest }: Secondary) => JSON.stringify(rest);
  /** A target's side effects, each with whether it's one of the move's own. */
  let secondaries: { secondary: Secondary; ofMove: boolean }[] | null = null;
  wrap(battle, 'runEvent', (run, args) => {
    const result = run(...args);

    if (args[0] === 'ModifySecondaries' && askers.at(-1)?.where === 'secondaries') {
      const { id } = args[3] as { id: string };
      const data = battle.dex.moves.get(id) as unknown as { secondaries?: Secondary[] | null };
      const own = (data.secondaries ?? []).map(withoutChance);
      secondaries = (result as Secondary[]).map(secondary => {
        const at = own.indexOf(withoutChance(secondary));

        if (at >= 0) {
          own.splice(at, 1);
        }

        return { secondary, ofMove: at >= 0 };
      });
    }

    return result;
  });
  wrap(actions, 'secondaries', (run, args) => {
    const before = secondaries;
    secondaries = null;

    try {
      return engine('secondaries', call => {
        // Only a side effect's own draw takes it off the list, so another can't shift the rest.
        if (call.kind !== 'random' || call.args[0] !== 100) {
          return undefined;
        }

        const next = secondaries?.shift();

        if (!next) {
          return undefined;
        }

        const { secondary, ofMove } = next;
        return { question: sideEffectQuestion(secondary), answer: below(secondary.chance), ofMove };
      })(() => run(...args));
    } finally {
      secondaries = before;
    }
  });

  // Stat changes to the user, such as Close Combat's, which roll even when they always happen.
  wrap(actions, 'selfDrops', (run, args) => {
    const { self = {} } = args[3] as {
      self?: { chance?: number; boosts?: Record<string, number> };
    };
    return engine('selfDrops', call =>
      call.kind === 'random' && call.args[0] === 100
        ? { question: sideEffectQuestion({ self }), answer: below(self.chance) }
        : undefined,
    )(() => run(...args));
  });

  // Handlers: the effect whose code is running asks, by the table.
  watchEffects(battle as Traced, {
    call: watched => {
      const { effect, event, holder } = watched;
      const at: At = { event, holder, drawn: 0 };

      const ask = () => {
        const roll = HANDLER_ROLLS[effect];
        const asked = roll && typeof roll === 'object' && 'questions' in roll ? roll.ask(at) : roll;
        at.drawn += 1;
        return asked;
      };

      return asking({ effect, where: event, ask }, () => watched.run());
    },
    deeper: run => run(),
  });
}
