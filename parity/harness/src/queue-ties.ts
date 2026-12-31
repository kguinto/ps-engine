// Names the ties in Showdown's action queue, for names.ts: between actions of one kind as
// the queue is sorted, and where White Herb's event actions go among those they're tied with.
// It also keeps the moment of the turn up to date as actions run.
//
// Each kind of action has its own question, by Showdown's order number for it, such as
// "t3:start:move-order" or "t3:after-p2a:switch-order", and a tie is recorded as an order of
// positions. Moves are sorted again before the first one is used, so their order as choices
// are committed decides nothing and isn't named.
//
// Where a new action goes among those it's tied with in the queue usually decides nothing,
// as the queue is sorted again before the next move. White Herb's event actions before
// 2026.6.17 aren't, so where one goes among another holder's is named after the action's
// moment, counting each one queued: "t3:after-p1a#2:event-place", as how many of those tied
// go ahead of it. When the queue is sorted with them, before a move moved up to go next,
// their tie is named as the moves' is, as an order of positions: "t3:after-p1a:event-order".
// Showdown picks the place with `random` inside `insertChoice`, so `random` is wrapped to
// catch that draw; any other draw while inserting, such as Quick Claw's as an action is
// resolved, is let through as a roll.
//
// Showdown's `resolveAction` and `runAction` are also where a random target is picked for a
// choice and then used, so this wraps them for random-targets.ts too, calling its hooks, so
// that each method has one wrapper.

import { wrapCall } from './method-wrap.ts';
import type { Moments } from './moments.ts';
import type { NamedRolls } from './named-rolls.ts';
import type { RandomTargets } from './random-targets.ts';
import type { Action, Battle, Pokemon } from './showdown.ts';
import { once } from './tie-sorting.ts';
import type { TieSorting } from './tie-sorting.ts';
import { positionsOf } from './tie-values.ts';

/** The order Showdown gives each kind of action, and the engine's name for a tie. */
const ACTION_ORDERS: Record<number, string> = {
  3: 'switch-order',
  5: 'before-turn-order',
  6: 'revival-order',
  // Only White Herb's event actions before 2026.6.17, sorted with the moves when one
  // moved up is next.
  99: 'event-order',
  103: 'switch-order',
  104: 'mega-order',
  107: 'charge-order',
  200: 'move-order',
};

/** Names the ties in one battle's action queue, and keeps its moment. */
export class QueueTies {
  #battle: Battle;

  #moments: Moments;

  #rolls: NamedRolls;

  #sorting: TieSorting;

  #targets: RandomTargets;

  /**
   * Moves are sorted again before the first one is used, so their order when choices are
   * made decides nothing.
   */
  #committing = false;

  /** Whether a new action is being put in the queue. */
  #inserting = false;

  /** The event action being put in the queue, and its name, if it's one. */
  #placing: { name: string; holder: Pokemon } | null = null;

  constructor(
    battle: Battle,
    moments: Moments,
    rolls: NamedRolls,
    sorting: TieSorting,
    targets: RandomTargets,
  ) {
    this.#battle = battle;
    this.#moments = moments;
    this.#rolls = rolls;
    this.#sorting = sorting;
    this.#targets = targets;
  }

  #actionQuestion(action: Action): string | undefined {
    const question = ACTION_ORDERS[action.order];
    return this.#committing && question === 'move-order' ? undefined : question;
  }

  /**
   * Wraps the queue's `sort`, `insertChoice` and `resolveAction`, and the battle's `random`,
   * `commitChoices`, `runAction` and `runSwitch`.
   */
  watch() {
    const battle = this.#battle;
    const moments = this.#moments;
    const rolls = this.#rolls;
    wrapCall(battle.queue, 'sort', sort => {
      const { list } = battle.queue;
      const names = new Map<string, string>();

      for (const action of list) {
        const question = this.#actionQuestion(action);

        if (question && !names.has(question)) {
          names.set(question, moments.now(question));
        }
      }

      const done = new Set<string>();

      const tie = (_: unknown[], start: number, end: number) => {
        const question = this.#actionQuestion(list[start] as Action);

        if (!question) {
          const what = (list[start] as Action).choice;
          rolls.unnamed.push({
            event: `queue ${what}`,
            order: positionsOf(list.slice(start, end)),
          });
        } else if (!done.has(question)) {
          done.add(question);
          const order = positionsOf(list.filter(a => this.#actionQuestion(a) === question));
          rolls.set(names.get(question) as string, { order }, 'queue', order);
        }
      };

      try {
        return this.#sorting.sortingWith({ tie }, sort);
      } finally {
        this.#committing = false;
      }
    });

    // Where to put a new action among ones it's tied with. The queue is sorted again
    // before the next move, so this decides nothing, except for an event action, which
    // only Champions' White Herb adds before 2026.6.17: those run before the queue is
    // sorted again. Each one inserted counts its moment, "t1:after-p1a#2:event-place",
    // and one tied with another Pokémon's is named there, as how many of those tied go
    // ahead of it. Ties with the same Pokémon's own change nothing.
    wrapCall(battle.queue, 'insertChoice', (run, choices: never) => {
      const before = { inserting: this.#inserting, placing: this.#placing };
      const choice = choices as Action | Action[];
      this.#inserting = true;
      this.#placing =
        !Array.isArray(choice) && choice.choice === 'event' && choice.pokemon
          ? { name: moments.numbered(moments.moment, 'event-place'), holder: choice.pokemon }
          : null;

      try {
        return run();
      } finally {
        this.#inserting = before.inserting;
        this.#placing = before.placing;
      }
    });
    wrapCall(battle, 'random', (run, from?: number, to?: number) => {
      if (!this.#inserting) {
        return run();
      }

      const drawn = rolls.from('tie', run) as number;

      // `insertChoice` always draws with both bounds, `random(first, last + 1)`, with those
      // tied from `first` up to `last`.
      if (this.#placing && from !== undefined && to !== undefined) {
        const tied = battle.queue.list.slice(from, to - 1);
        const { name, holder } = this.#placing;

        if (tied.some(action => action.pokemon !== holder)) {
          rolls.set(name, { number: drawn - from }, 'queue event', positionsOf(tied));
        }
      }

      return drawn;
    });

    wrapCall(battle.queue, 'resolveAction', (run, choice: Action) => {
      // This makes real rolls, such as Quick Claw's, even while inserting.
      const before = this.#inserting;
      this.#inserting = false;

      try {
        return this.#targets.resolving(choice, run);
      } finally {
        this.#inserting = before;
      }
    });

    wrapCall(battle, 'commitChoices', run => {
      if (!battle.midTurn) {
        moments.moment = 'start';
      }

      this.#committing = true;
      return run();
    });

    wrapCall(battle, 'runAction', (run, action: Action) => {
      if (action.choice === 'residual') {
        moments.moment = 'end';
      } else if (action.choice === 'beforeTurn') {
        moments.moment = 'start';
      } else if (action.choice === 'runSwitch') {
        moments.moment = 'switch-in';
      } else if (action.pokemon) {
        moments.moment = `after-${action.pokemon.getSlot()}`;
      }

      this.#targets.running(action);
      return run();
    });

    wrapCall(battle.actions, 'runSwitch', run => {
      const before = moments.moment;
      moments.moment = 'switch-in';
      const name = moments.now('effect-order');

      try {
        return this.#sorting.sortingWith(
          once(this.#sorting.pokemonSorting(name, 'switch-in')),
          run,
        );
      } finally {
        moments.moment = before;
      }
    });
  }
}
