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
// - **An effect's rolls** are drawn while its handler runs, which `effect-calls.ts` watches,
//   naming the effect as coverage does. The question comes from `HANDLER_ROLLS`, a table of
//   effect to question built from reading Showdown's Champions code.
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
interface Call {
  kind: 'chance' | 'random' | 'sample';
  args: unknown[];
  /** Whether a number was drawn, and if so, whether names.ts counts it as a roll. */
  drawn: 'roll' | 'other' | null;
}

/** A question, and how to turn the call's result into its answer if it isn't the answer itself. */
interface Asked {
  question: string;
  answer?: (result: unknown) => Answer;
}

/** Where a handler is in its run, for an effect whose handlers ask more than one question. */
interface At {
  /** Showdown's event, such as `Start`, or the callback's name. */
  event: string;
  /** Who has the effect. */
  holder: unknown;
  /** How many numbers the handler has drawn before this one. */
  drawn: number;
}

/** An effect whose handlers ask more than one question: which ones, and how to tell. */
interface Choosing {
  questions: string[];
  ask(at: At): string | undefined;
}

/** What an effect's handler asks: one question, or one of several. */
type HandlerRoll = string | Asked | Choosing;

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

/** Effect Spore's result, by `random(100)`. */
function sporeResult(result: unknown): string {
  const r = result as number;

  if (r < 11) {
    return 'slp';
  }

  if (r < 21) {
    return 'par';
  }

  return r < 30 ? 'psn' : 'nothing';
}

/** Moody raises a stat, then lowers another, but skips the raise when every stat is at +6. */
const moody: Choosing = {
  questions: ['raises', 'lowers'],
  ask: ({ drawn, holder }) => {
    const { boosts } = holder as Pokemon;
    const canRaise = ['atk', 'def', 'spa', 'spd', 'spe'].some(stat => (boosts[stat] ?? 0) < 6);
    return drawn === 0 && canRaise ? 'raises' : 'lowers';
  },
};

/** An effect whose handler for one event asks one question, and for another a different one. */
const byEvent = (questions: Record<string, string>): Choosing => ({
  questions: Object.values(questions),
  ask: ({ event }) => questions[event],
});

/**
 * The question each effect's handler asks when it draws a number, from reading Showdown's
 * Champions code (`data/mods/champions` over `data`): every effect there that draws, apart from
 * Curse, whose random target `names.ts` names. The names are coverage's, from `effect-calls.ts`,
 * and the questions are those that roll names use (`rolls.rs`), checked by a test. An effect that
 * draws in a handler without an entry here is an error.
 */
export const HANDLER_ROLLS: Record<string, HandlerRoll> = {
  'ability:cursedbody': 'activates',
  'ability:cutecharm': 'activates',
  'ability:effectspore': { question: 'result', answer: sporeResult },
  'ability:flamebody': 'activates',
  // Which of the strongest moves to reveal: a move and its user.
  'ability:forewarn': { question: 'move', answer: r => (r as [{ id: string }])[0].id },
  'ability:harvest': 'activates',
  'ability:healer': 'activates',
  'ability:moody': moody,
  'ability:pickup': 'from',
  'ability:poisonpoint': 'activates',
  'ability:poisontouch': 'activates',
  'ability:quickdraw': 'activates',
  'ability:shedskin': 'activates',
  'ability:static': 'activates',
  'ability:toxicchain': 'activates',
  'ability:trace': 'target',
  'condition:confusion': byEvent({ Start: 'turns', BeforeMove: 'hurts-itself' }),
  'condition:frz': 'thaw',
  'condition:lockedmove': 'turns',
  'condition:par': 'stopped',
  'condition:partiallytrapped': 'turns',
  'condition:slp': 'turns',
  // Protect and the moves like it.
  'condition:stall': 'works',
  // A two-turn move called by another, whose target has fainted, picks a foe's position.
  'condition:twoturnmove': 'target',
  'item:focusband': 'focusband',
  'item:quickclaw': 'activates',
  'move:acupressure': 'stat',
  'move:allyswitch': 'works',
  // The condition's code is in the move's data, so it goes by the move's name.
  'move:attract': 'stopped',
  'move:conversion2': 'type',
  'move:direclaw': 'status',
  'move:ficklebeam': 'double-power',
  'move:shellsidearm': 'physical',
  'move:sleeptalk': 'move',
  'move:triattack': 'status',
};

/** Every question the table can give, to check against the engine's list. */
export const handlerQuestions = (): string[] =>
  Object.values(HANDLER_ROLLS).flatMap(roll => {
    if (typeof roll === 'string') {
      return [roll];
    }

    return 'questions' in roll ? roll.questions : [roll.question];
  });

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

/** A way to ask for a number, with its arguments. */
const describeCall = ({ kind, args }: Call) => {
  const shown = args.map(a => (Array.isArray(a) ? `[${a.map(asAnswer).join(', ')}]` : String(a)));
  return `${kind === 'chance' ? 'randomChance' : kind}(${shown.join(', ')})`;
};

/** Watches a battle's rolls, calling `seen` with each one's outcome. Throws for a roll it can't
 * attribute. `names` is the battle's namer, which says which numbers are ties and targets. */
export function watchOutcomes(battle: Battle, names: Names, seen: (outcome: Outcome) => void) {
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

    const { question, answer = asAnswer } = typeof asked === 'string' ? { question: asked } : asked;
    seen({
      effect: asker.effect,
      question,
      answer: answer(result),
      possible: possibleAnswers(call, answer),
    });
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

  engineMethod(actions, 'hitStepMoveHitLoop', call => {
    // Triple Axel and Population Bomb check accuracy for each hit.
    if (call.kind === 'chance') {
      return 'accuracy';
    }

    if (call.kind === 'sample') {
      return 'hits';
    }

    // Loaded Dice: 4 or 5 hits rather than 2 or 3, and 4 to 10 rather than 10.
    const [from, to] = call.args as [number, number | undefined];

    if (to !== undefined) {
      return 'hits';
    }

    if (from === 2) {
      return { question: 'hits', answer: r => 5 - (r as number) };
    }

    return from === 7 ? { question: 'hits', answer: r => 10 - (r as number) } : undefined;
  });

  engineMethod(actions, 'getDamage', call => (call.kind === 'chance' ? 'crit' : undefined));

  // Confusion's damage to its own Pokémon too: it's the same roll.
  engineMethod(battle, 'randomizer', call =>
    call.kind === 'random' && call.args[0] === 16
      ? { question: 'damage', answer: r => 100 - (r as number) }
      : undefined,
  );

  // Roar, Whirlwind, Dragon Tail and Circle Throw.
  engineMethod(battle, 'getRandomSwitchable', call =>
    call.kind === 'sample' ? 'dragged-in' : undefined,
  );

  type Secondary = Parameters<typeof sideEffectQuestion>[0] & { chance?: number };

  // A move's side effects: one `random(100)` for each, in the list that `ModifySecondaries`
  // gives, which can take some away.
  let secondaries: Secondary[] | null = null;
  wrap(battle, 'runEvent', (run, args) => {
    const result = run(...args);

    if (args[0] === 'ModifySecondaries' && askers.at(-1)?.where === 'secondaries') {
      secondaries = [...(result as Secondary[])];
    }

    return result;
  });
  wrap(actions, 'secondaries', (run, args) => {
    const before = secondaries;
    secondaries = null;

    try {
      return engine('secondaries', call => {
        const secondary = secondaries?.shift();

        if (call.kind !== 'random' || call.args[0] !== 100 || !secondary) {
          return undefined;
        }

        return { question: sideEffectQuestion(secondary), answer: below(secondary.chance) };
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
