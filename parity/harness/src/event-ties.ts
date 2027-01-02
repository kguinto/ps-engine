// Names the ties between the handlers of Showdown's events, for names.ts: which moment or
// use each event's sort is named after, and whether the engine settles it by position or by
// effect.
//
// It wraps `eachEvent`, `fieldEvent` and `runEvent`, and works out a name for the sort each
// is about to make before it runs, from the event and what it's run on, then hands
// tie-sorting.ts a Sorting that records the order under that name. The end of a turn
// (Residual) is named step by step by end-of-turn-ties.ts. The rest are named so:
//
// - After a move's use, or the stage of it, for a change of the weather or the terrain:
//   "t3:p1a:sunnyday:weather-order", with each later change of the same kind in the use
//   counted in the stage's place, as Skill Swap moving Cloud Nine ends it on one Pokémon
//   and starts it on another: "t3:p1b:skillswap:change2:weather-order".
// - After a move's use, or the stage of it: as Damp checks whether it can be used,
//   "t3:p1a:explosion:try-move:effect-order"; as Soundproof reacts to one aimed at a side,
//   "t3:p1a:healbell:try-hit-side:effect-order"; once its hits are done,
//   "t3:p1a:bulletseed:after-hits:effect-order". Those that may stop it before it's used, as
//   a foe's Imprison does, are named after the use it would be:
//   "t3:p1a:nastyplot:before-move:effect-order".
// - After one hit, the use and the Pokémon hit, and the event: its power,
//   "t3:p1a:earthquake:p2b:power-order", its final modifiers to damage, those that may take
//   its side effects away, "t3:p1a:fakeout:p2a:secondaries-order", and its accuracy,
//   "t3:p1a:rockslide:p2b:accuracy-order", with the hit for one checked again before a
//   later hit: "t3:p1a:tripleaxel:p2b:hit2:accuracy-check-order".
// - After a Pokémon and what's happening to it, counted each time they come up: the item
//   just used, "t3:p2a:airballoon:after-use-item:effect-order"; the berry it may be stopped
//   eating, "t3:p2a:sitrusberry:try-eat-item:effect-order"; what heals it, as those that may
//   change how much, "t3:p1a:drain:try-heal:effect-order"; the status or condition that
//   would start, "t3:p2a:slp:set-status:effect-order",
//   "t3:p2a:confusion:try-add-volatile:effect-order"; and what caused a change to its stats,
//   as Clear Body may stop it, "t3:p2a:charm:try-boost:effect-order", or Mirror Herb reacts
//   once it's made, "t3:p2a:dragondance:after-boost:effect-order".
// - After a Pokémon's position alone, counted the same way: the Damage event as it's about
//   to lose HP, "t3:hp-loss-p2a#2:effect-order"; DisableMove as the turn starts, after the
//   Pokémon whose moves are checked, "t3:disable-move-p1a:effect-order"; and TrapPokemon and
//   MaybeTrapPokemon, after the Pokémon worked out for, "t3:trap-pokemon-p1a:effect-order",
//   "t3:maybe-trap-pokemon-p1a:effect-order".
//
// The check for waiting effects (Update) sorts the Pokémon on the field, named as the check
// is, "t3:p1b:fling:effect-order", by position, then each one's own effects, such as two
// volatiles, which can tie too: those are named after the check with a question of their
// own, "t3:p1b:fling:own-effect-order", by effect, so both can tie in one check. Two
// Pokémon's own ties in one check share one value, as the engine settles both with one roll.
//
// It relies on moments.ts for the moment, step and use, which the queue's and the moves'
// parts keep up to date.

import { endOfTurnSorting } from './end-of-turn-ties.ts';
import { wrapCall } from './method-wrap.ts';
import type { Moments } from './moments.ts';
import { useName } from './moments.ts';
import type { NamedRolls } from './named-rolls.ts';
import type { RollValue } from './scenario.ts';
import type { ActiveMove, Battle, Effect, Handler } from './showdown.ts';
import { once } from './tie-sorting.ts';
import type { Sorting, TieSorting } from './tie-sorting.ts';
import { describe, effectId, effectOrder, isPokemon, orderOf, positioned } from './tie-values.ts';

/** A check for waiting effects (Update) being run, and what it has named. */
interface UpdateCheck {
  /**
   * The name for a tie between one Pokémon's own effects in the check, such as
   * "p1b:fling:own-effect-order" for the check "p1b:fling:effect-order".
   */
  name: string;
  /** The effects this check has put in order under its name, if it has. */
  pairs: [string, string][] | null;
}

const EVENT_ORDERS: Record<string, string> = {
  WeatherChange: 'weather-order',
  TerrainChange: 'terrain-order',
};

/**
 * The events of one hit whose ties are named after it, with the engine's name for a tie
 * in each, and whether the Pokémon hit is the event's target rather than its source.
 */
const HIT_ORDERS: Record<string, { question: string; hitIsTarget: boolean }> = {
  TryPrimaryHit: { question: 'primary-hit-order', hitIsTarget: true },
  BasePower: { question: 'power-order', hitIsTarget: false },
  ModifyAtk: { question: 'attack-order', hitIsTarget: false },
  ModifySpA: { question: 'attack-order', hitIsTarget: false },
  ModifyDef: { question: 'defense-order', hitIsTarget: true },
  ModifySpD: { question: 'defense-order', hitIsTarget: true },
  ModifyDamage: { question: 'damage-order', hitIsTarget: false },
  ModifyAccuracy: { question: 'accuracy-order', hitIsTarget: true },
  Accuracy: { question: 'accuracy-check-order', hitIsTarget: true },
  ModifySecondaries: { question: 'secondaries-order', hitIsTarget: true },
};

/** The engine's stage for each event that may stop something starting on a Pokémon. */
const STARTING_STAGES: Record<string, string> = {
  SetStatus: 'set-status',
  TryAddVolatile: 'try-add-volatile',
};

/** The events that check a move's accuracy, again before each later hit for some moves. */
const ACCURACY_EVENTS = new Set(['ModifyAccuracy', 'Accuracy']);

/** The names of ties in one hit, which name each effect as well as its holder. */
const HIT_QUESTIONS = new Set(Object.values(HIT_ORDERS).map(order => order.question));

/** The engine's moment for each event that works out whether a Pokémon is trapped. */
const TRAP_MOMENTS: Record<string, string> = {
  TrapPokemon: 'trap-pokemon',
  MaybeTrapPokemon: 'maybe-trap-pokemon',
};

/** These events are sorted without using speed. */
const UNSORTED = new Set(['Invulnerability', 'TryHit', 'DamagingHit', 'EntryHazard']);

/** Names the ties between the handlers of one battle's events. */
export class EventTies {
  #battle: Battle;

  #moments: Moments;

  #rolls: NamedRolls;

  #sorting: TieSorting;

  /** The check for waiting effects being run, if one is. */
  #update: UpdateCheck | null = null;

  constructor(battle: Battle, moments: Moments, rolls: NamedRolls, sorting: TieSorting) {
    this.#battle = battle;
    this.#moments = moments;
    this.#rolls = rolls;
    this.#sorting = sorting;
  }

  /** Wraps `eachEvent`, `fieldEvent` and `runEvent`. */
  watch() {
    const battle = this.#battle;
    const moments = this.#moments;
    wrapCall(battle, 'eachEvent', (run, event: string) => {
      // Nothing in Champions uses this one, so it isn't a moment.
      if (event === 'BeforeTurn') {
        return this.#sorting.sortingWith(this.#sorting.pokemonSorting(null, event), run);
      }

      // A use can change the weather or the terrain more than once, and each change is
      // sorted again, so those are counted in the use.
      const field = EVENT_ORDERS[event];
      const name = field ? moments.fieldChange(field) : moments.now('effect-order');

      // In Update, each Pokémon's own effects are sorted as it runs on it, under a name of
      // their own, so that they and the Pokémon can both tie in one check. The check's name
      // always ends so, as Update has no question of its own in EVENT_ORDERS; if it didn't,
      // its own ties would be left unnamed rather than share the Pokémon's name.
      const before = this.#update;
      const own = /:effect-order$/;
      this.#update =
        event === 'Update' && own.test(name)
          ? { name: name.replace(own, ':own-effect-order'), pairs: null }
          : null;

      try {
        return this.#sorting.sortingWith(once(this.#sorting.pokemonSorting(name, event)), run);
      } finally {
        this.#update = before;
      }
    });

    wrapCall(battle, 'fieldEvent', (run, event: string) => {
      if (event !== 'Residual') {
        return this.#sorting.sortingWith(this.#handlerSorting(event, null), run);
      }

      const before = moments.step;

      try {
        return this.#sorting.sortingWith(endOfTurnSorting(moments, this.#rolls), run);
      } finally {
        moments.step = before;
      }
    });

    wrapCall(
      battle,
      'runEvent',
      (
        run,
        event: string,
        target: never,
        source: never,
        effect: never,
        value: never,
        _on: never,
        fast: never,
      ) => {
        if (UNSORTED.has(event) || fast) {
          return run();
        }

        const name = this.#nameFor(event, target, source, effect, value);
        return this.#sorting.sortingWith(this.#handlerSorting(event, name), run);
      },
    );
  }

  /** The name for the sort `runEvent` is about to make, counting it, or null if it has none. */
  #nameFor(
    event: string,
    target: unknown,
    source: unknown,
    effect: unknown,
    value: unknown,
  ): string | null {
    const moments = this.#moments;
    const { use, lastUse } = moments;

    if (event === 'AfterMove' && lastUse) {
      return `${lastUse.name}:after-move:effect-order`;
    }

    if ((event === 'MoveAborted' || event === 'BeforeMove') && isPokemon(target)) {
      // Before a move is used, and once it's stopped there, it's named as the use it
      // would be.
      const slot = target.getSlot();
      const { id } = effect as Effect;
      const n = moments.peek(`${slot}:${id}`);
      const stage = event === 'BeforeMove' ? 'before-move' : 'move-aborted';
      return `${useName(slot, id, n)}:${stage}:effect-order`;
    }

    if (event === 'TryMove' && use) {
      // Named after the use, which was counted as it started, as the engine counts it.
      return `${use.name}:try-move:effect-order`;
    }

    if (event === 'TryHitSide' && use) {
      // Named after the use, as for TryMove.
      return `${use.name}:try-hit-side:effect-order`;
    }

    if (event === 'AfterMoveSecondary' && use) {
      // Once an attack's hits are done, named after the use, as for TryMove.
      return `${use.name}:after-move-secondary:effect-order`;
    }

    if (event === 'AfterMega') {
      return moments.now('effect-order');
    }

    if (event === 'AfterUseItem' && isPokemon(target) && target.isActive) {
      // Named after the item that was used and its user, as Showdown passes the item.
      // Counted here, whether or not anything handles the event, as the engine counts.
      return this.#counted(target.getSlot(), effectId(value as Effect), 'after-use-item');
    }

    if (event === 'TryEatItem' && isPokemon(target)) {
      // Named after the berry and its eater, as Showdown passes the berry. Counted
      // every time, tied or not, as the engine counts.
      return this.#counted(target.getSlot(), effectId(value as Effect), 'try-eat-item');
    }

    if (event === 'TryHeal' && isPokemon(target) && effect) {
      // Named after the Pokémon to be healed and what heals it, as Showdown passes the
      // effect. Counted every time, tied or not, as the engine counts.
      return this.#counted(target.getSlot(), effectId(effect as Effect), 'try-heal');
    }

    if (event in STARTING_STAGES && isPokemon(target)) {
      // Named after the Pokémon and what would start on it, as Showdown passes the
      // status or condition. Counted every time, tied or not, as the engine counts.
      const stage = STARTING_STAGES[event] as string;
      return this.#counted(target.getSlot(), effectId(value as Effect), stage);
    }

    if (event === 'TryBoost' && isPokemon(target) && effect) {
      // Named after the Pokémon whose stats change and what caused it, as Showdown
      // passes the effect. Counted every time, tied or not, as the engine counts.
      return this.#counted(target.getSlot(), effectId(effect as Effect), 'try-boost');
    }

    if (event === 'AfterBoost' && isPokemon(target) && effect) {
      // Once the change is made, named the same way, and counted every time too.
      return this.#counted(target.getSlot(), effectId(effect as Effect), 'after-boost');
    }

    if (event === 'Damage' && isPokemon(target)) {
      // Counted every time, tied or not, as the engine counts.
      return moments.numbered(`hp-loss-${target.getSlot()}`, 'effect-order');
    }

    if (event === 'DisableMove' && isPokemon(target)) {
      // Counted every time, tied or not, as the engine counts.
      return moments.numbered(`disable-move-${target.getSlot()}`, 'effect-order');
    }

    if (event in TRAP_MOMENTS && isPokemon(target)) {
      // Counted every time, tied or not, as the engine counts.
      const moment = TRAP_MOMENTS[event] as string;
      return moments.numbered(`${moment}-${target.getSlot()}`, 'effect-order');
    }

    if (event === 'Update' && this.#update) {
      // One Pokémon's own effects, in the check for waiting effects that runs it on
      // each Pokémon: named after the check.
      return this.#update.name;
    }

    if (event in HIT_ORDERS && use && isPokemon(target) && isPokemon(source)) {
      // Both are Pokémon only in an attack: a stat worked out for anything else, as
      // `getStat` does, has no source.
      const { question, hitIsTarget } = HIT_ORDERS[event] as (typeof HIT_ORDERS)[string];
      const hit = hitIsTarget ? target : source;
      let stage = use.stage?.startsWith('hit') ? use.stage : null;

      if (ACCURACY_EVENTS.has(event)) {
        // A move that checks its accuracy again does it before the hit, in the hit
        // loop, once it has counted the hit but before the hit has set the stage.
        const { hit: number } = effect as ActiveMove & { hit?: number };
        stage =
          moments.hitLoop === use && number !== undefined && number > 1 ? `hit${number}` : null;
      }

      return [use.name, hit.getSlot(), stage, question].filter(Boolean).join(':');
    }

    return null;
  }

  /**
   * The name for the effects that react to something happening to a Pokémon, after it,
   * what's happening and the stage, counting it: the effects that react once an item has
   * been used, that may stop a berry being eaten or something starting on it, or that may
   * change how much it's healed or a change to its stats, or react once that's made.
   */
  #counted(holder: string, what: string, stage: string): string {
    const n = this.#moments.count(`${holder}:${what}:${stage}`);
    return `${holder}:${what}${n > 1 ? `#${n}` : ''}:${stage}:effect-order`;
  }

  #handlerSorting(event: string, name: string | null): Sorting {
    const sorting: Sorting = {
      tie: (list, start, end, groups) => {
        const handlers = list as Handler[];

        if (!name) {
          this.#rolls.unnamed.push({ event, order: handlers.slice(start, end).map(describe) });
          return;
        }

        // The engine settles these by effect, as one Pokémon can have several in the list.
        const question = name.slice(name.lastIndexOf(':') + 1);
        // One Pokémon's effects can tie in the Damage, DisableMove and trapping events too,
        // and the engine's event runner settles TryEatItem's, TryHeal's, TryHitSide's,
        // BeforeMove's, MoveAborted's, AfterMove's, AfterMoveSecondary's, AfterUseItem's,
        // SetStatus's, TryAddVolatile's, TryBoost's, AfterBoost's and AfterMega's by effect
        // as well, and one Pokémon's own in Update.
        const byEffect =
          HIT_QUESTIONS.has(question) ||
          name.endsWith(':try-move:effect-order') ||
          name.endsWith(':try-hit-side:effect-order') ||
          name.endsWith(':before-move:effect-order') ||
          name.endsWith(':move-aborted:effect-order') ||
          name.endsWith(':after-move:effect-order') ||
          name.endsWith(':after-move-secondary:effect-order') ||
          event === 'Damage' ||
          event === 'DisableMove' ||
          event === 'TryEatItem' ||
          event === 'TryHeal' ||
          event === 'AfterUseItem' ||
          event === 'TryBoost' ||
          event === 'AfterBoost' ||
          event === 'AfterMega' ||
          event === 'Update' ||
          event in STARTING_STAGES ||
          event in TRAP_MOMENTS;
        const named = positioned(handlers, groups);
        let value: RollValue | null = null;

        if (named) {
          value = byEffect ? effectOrder(named) : orderOf(named);
        }

        if (event === 'Update' && this.#update && value && 'effect_order' in value) {
          this.#setUpdate(this.#update, value.effect_order, handlers.map(describe));
          return;
        }

        this.#rolls.set(name, value, event, handlers.map(describe));
      },
    };
    return name ? once(sorting) : sorting;
  }

  /**
   * Names a tie between one Pokémon's own effects in a check for waiting effects, by
   * effect under the check's name for them.
   *
   * @remarks
   * If another Pokémon's own effects tied earlier in the same check, this one's are added
   * to the same value, as the engine settles both groups with one roll. Anything else
   * already under the name, such as the same Pokémon again, leaves this tie unnamed.
   */
  #setUpdate(check: UpdateCheck, pairs: [string, string][], tied: string[]) {
    const rolls = this.#rolls;
    const id = rolls.id(check.name);
    const current = rolls.named[id];
    const mine = check.pairs;

    if (!current) {
      const first = [...pairs];
      this.#update = { ...check, pairs: first };
      rolls.named[id] = { effect_order: first };
    } else if (
      mine &&
      'effect_order' in current &&
      current.effect_order === mine &&
      !pairs.some(([position]) => mine.some(([other]) => other === position))
    ) {
      mine.push(...pairs);
    } else {
      rolls.unnamed.push({ event: `Update (${id} again)`, order: tied });
    }
  }
}
