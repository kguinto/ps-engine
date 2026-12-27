// The question each effect's handler asks when it draws a number, such as sleep's `turns` or
// Focus Band's `focusband`, for `outcomes.ts`, which watches the draws and attributes them. This
// is the part that changes when Showdown's Champions code does: an effect that starts to draw, or
// draws for a new reason, needs its entry here.
//
// Most effects ask one question whatever they draw. Some turn the number into the answer first,
// as Effect Spore does with its `random(100)`, and a few ask more than one question, told apart by
// the event or by how many numbers the handler has drawn, as Moody does.

import type { Pokemon } from './showdown.ts';

/**
 * A question, and how to turn the call's result into its answer if it isn't the answer itself.
 * Every answer a handler works out is an id, a kind of `Answer` in `outcomes.ts`.
 */
export interface HandlerAsked {
  question: string;
  answer?: (result: unknown) => string;
}

/** Where a handler is in its run, for an effect whose handlers ask more than one question. */
export interface At {
  /** Showdown's event, such as `Start`, or the callback's name. */
  event: string;
  /** Who has the effect. */
  holder: unknown;
  /** How many numbers the handler has drawn before this one. */
  drawn: number;
}

/** An effect whose handlers ask more than one question: which ones, and how to tell. */
export interface Choosing {
  questions: string[];
  ask(at: At): string | undefined;
}

/** What an effect's handler asks: one question, or one of several. */
export type HandlerRoll = string | HandlerAsked | Choosing;

/** Effect Spore's result, by `random(100)`: sleep below 11, paralysis below 21, poison below 30. */
export function sporeResult(result: unknown): string {
  const r = result as number;

  if (r < 11) {
    return 'slp';
  }

  if (r < 21) {
    return 'par';
  }

  return r < 30 ? 'psn' : 'nothing';
}

/**
 * Forewarn's pick among the strongest moves, a move and the foe that has it, such as
 * `closecombat:b`: the foe by its position's letter, as `outcomes.ts` writes a Pokémon, so two
 * foes with the same move are different answers, as they are in the engine.
 */
export function forewarnPick(result: unknown): string {
  const [move, foe] = result as [{ id: string }, Pokemon];
  return `${move.id}:${foe.getSlot().slice(-1)}`;
}

/** Moody raises a stat, then lowers another, but skips the raise when every stat is at +6. */
export const moody: Choosing = {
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
 * and the questions are those that roll names use (`roll_name.rs`), checked by a test. An effect that
 * draws in a handler without an entry here is an error.
 */
export const HANDLER_ROLLS: Record<string, HandlerRoll> = {
  'ability:cursedbody': 'activates',
  'ability:cutecharm': 'activates',
  'ability:effectspore': { question: 'result', answer: sporeResult },
  'ability:flamebody': 'activates',
  // Which of the strongest moves to reveal: a move and its user.
  'ability:forewarn': { question: 'move', answer: forewarnPick },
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
