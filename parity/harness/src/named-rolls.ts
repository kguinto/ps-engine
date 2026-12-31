// The ties and random targets names.ts has named in the current step, and those it couldn't.
//
// Each name is written with the turn in front, "t3:...", as the engine is given it. Within a
// step the first answer under a name is kept; another under the same name, or a tie with no
// value the engine could be told, such as one at a moment without a name, goes on the list
// of unnamed ties, by event, marked "again" if it had a name (repeated-names.ts reads that
// mark). The recorder takes both lists at the end of each step.
//
// It also says where the number being drawn comes from, a roll, a tie or a target, which
// decides what the engine is told about it (outcomes.ts and the recorder read it).

import type { RollValue, UnnamedTie } from './scenario.ts';
import type { Battle } from './showdown.ts';

/** Where a number came from, which decides what the engine is told about it. */
export type Source = 'roll' | 'tie' | 'target';

/** What has been named in the current step of one battle. */
export class NamedRolls {
  /** Each named tie or target's value, by its name with the turn. */
  named: Record<string, RollValue> = {};

  /** Ties that couldn't be named, or whose name was already used in the step. */
  unnamed: UnnamedTie[] = [];

  /** Where the number being drawn now comes from. */
  source: Source = 'roll';

  #battle: Battle;

  constructor(battle: Battle) {
    this.#battle = battle;
  }

  /** Starts a new step, and returns what the last one had. */
  take() {
    const { named, unnamed } = this;
    this.named = {};
    this.unnamed = [];
    return { named, unnamed };
  }

  /** A name with the turn in front, as the engine is given it. */
  id(name: string): string {
    return `t${this.#battle.turn}:${name}`;
  }

  /**
   * Names a tie, or lists it as unnamed if it has no value or its name is already used.
   *
   * @param tied - the tied items as written in an unnamed tie
   */
  set(name: string, value: RollValue | null, event: string, tied: string[]) {
    const id = this.id(name);

    if (value && !(id in this.named)) {
      this.named[id] = value;
    } else {
      this.unnamed.push({ event: value ? `${event} (${id} again)` : event, order: tied });
    }
  }

  /** Runs something whose numbers come from `source`. */
  from<T>(source: Source, run: () => T): T {
    const before = this.source;
    this.source = source;

    try {
      return run();
    } finally {
      this.source = before;
    }
  }
}
