// Where one battle is, for naming its ties and random targets: the moment, the end-of-turn
// step, the moves being used, and how many times each thing has come up this turn.
//
// names.ts's parts share one of these. The queue's part sets the moment as actions run
// ("start", "after-p1a", "switch-in", "end"), the events' part sets the step of the end of
// a turn being run, and the moves' part keeps the stack of moves being used, which a move
// used inside another, as through Dancer, adds to. A name for what's happening now is made
// from the innermost use if there is one, and otherwise from the step or the moment.
//
// A thing is counted whenever it comes up, tied or not, so that a tie early in a turn
// doesn't change the names of later ones. The counts start again each turn, read from the
// battle's turn as they're asked for. That includes each change of the weather or the
// terrain in one use, as Skill Swap moving Cloud Nine makes two: the second is named
// "p1b:skillswap:change2:weather-order".

import type { Battle } from './showdown.ts';

/** A move being used. */
export interface Use {
  user: string;
  move: string;
  /** "p1a:bulletseed", or "p1a:bulletseed#2" the second time in a turn. */
  name: string;
  /** "hit2" or "after-hits", when that's where it is. */
  stage: string | null;
}

/** A use's name, "p1a:bulletseed", with "#2" for the second time in a turn. */
export const useName = (slot: string, move: string, n: number) =>
  n > 1 ? `${slot}:${move}#${n}` : `${slot}:${move}`;

/** Where one battle is, and how many times each thing has come up this turn. */
export class Moments {
  /** The moment of the turn, such as "start" or "after-p1a". */
  moment = 'start';

  /** The end-of-turn step being run. */
  step: string | null = null;

  /** The use that last finished, for the effects that react once it has. */
  lastUse: Use | null = null;

  /** The use whose hits are being run, which checks its accuracy again before each. */
  hitLoop: Use | null = null;

  #battle: Battle;

  #uses: Use[] = [];

  #counts = new Map<string, number>();

  #turn = 0;

  constructor(battle: Battle) {
    this.#battle = battle;
  }

  /** The innermost move being used, if one is. */
  get use(): Use | undefined {
    return this.#uses.at(-1);
  }

  /** Counts something coming up, and returns how many times it has this turn. */
  count(what: string): number {
    if (this.#battle.turn !== this.#turn) {
      this.#turn = this.#battle.turn;
      this.#counts.clear();
    }

    const n = (this.#counts.get(what) ?? 0) + 1;
    this.#counts.set(what, n);
    return n;
  }

  /** How many times something will have come up this turn once it comes up again. */
  peek(what: string): number {
    return (this.#battle.turn === this.#turn ? (this.#counts.get(what) ?? 0) : 0) + 1;
  }

  /** The name for what's happening now, counting it. */
  now(question: string): string {
    const use = this.step === null ? this.use : undefined;

    if (use) {
      return [use.name, use.stage, question].filter(part => part !== null).join(':');
    }

    const moment = this.step ?? this.moment;
    return this.numbered(moment, question);
  }

  /**
   * The name for a change of the weather or the terrain, whose question is `question`,
   * counting it. Inside a use, the first change of each kind in it is named after the use,
   * as `now` names it, and each later one gets "change2", "change3" and so on in the
   * stage's place: "p1b:skillswap:change2:weather-order", as Skill Swap moving Cloud Nine
   * ends it on the target and then starts it on the user. Outside a use, it's named as
   * `now` names it.
   */
  fieldChange(question: string): string {
    const use = this.step === null ? this.use : undefined;

    if (!use) {
      return this.now(question);
    }

    // Keyed by the use's name, which is counted in the turn, so each use starts from 1.
    const n = this.count(`field-change:${use.name}:${question}`);
    const stage = n > 1 ? `change${n}` : use.stage;
    return [use.name, stage, question].filter(part => part !== null).join(':');
  }

  /** The name for a question at a moment, counting it: "end#2:effect-order" the second time. */
  numbered(moment: string, question: string): string {
    const n = this.count(`${moment}:${question}`);
    return `${n > 1 ? `${moment}#${n}` : moment}:${question}`;
  }

  /** Notes the end-of-turn step that the handler Showdown is about to run is in. */
  enterStep(step: string) {
    this.step = step;
  }

  /** Runs a move's use, outside any end-of-turn step it's used in. */
  whileUsing<T>(use: Use, run: () => T): T {
    const { step } = this;
    this.step = null;
    this.#uses.push(use);

    try {
      return run();
    } finally {
      this.#uses.pop();
      this.step = step;
    }
  }
}
