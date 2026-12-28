// Names the speed ties and random targets in a battle, the way the engine does.
//
// Showdown breaks ties by shuffling whatever was tied, often where the order can't
// matter. The engine only rolls for ties that matter, so the two can't share one list
// of numbers for them. Instead, each order is recorded under the engine's name for that
// moment, such as "t3:after-p2a:move-order", and given to the engine by name. Random
// targets work the same way. Ties within an effect are named after it, as
// "t3:p1a:bulletseed:after-hits:effect-order", or for the effects that react once an item
// has been used, after the item and its user: "t3:p2a:airballoon:after-use-item:effect-order",
// and those that may stop a berry being eaten, after the berry and its eater:
// "t3:p2a:sitrusberry:try-eat-item:effect-order", and those that may change how much a
// Pokémon is healed, after it and what heals it: "t3:p1a:drain:try-heal:effect-order".
// Those that check whether a move can be used, as Damp does, are named after the use:
// "t3:p1a:explosion:try-move:effect-order", as are those that react as a move aimed at a
// side is about to act, as Soundproof does to Heal Bell:
// "t3:p1a:healbell:try-hit-side:effect-order", and those that may stop it before it's used,
// as a foe's Imprison does, after the use it would be:
// "t3:p1a:nastyplot:before-move:effect-order". Those that may stop a status or condition
// starting on a Pokémon are named after it and what would start:
// "t3:p2a:slp:set-status:effect-order", "t3:p2a:confusion:try-add-volatile:effect-order",
// and those that may change or stop a change to a Pokémon's stats, as Clear Body does, after
// it and what caused the change: "t3:p2a:charm:try-boost:effect-order", and those that react
// once it's made, as Mirror Herb does: "t3:p2a:dragondance:after-boost:effect-order".
// Ties in the events of one hit, such as its power or its final modifiers to damage, are
// named after the hit and the event: "t3:p1a:earthquake:p2b:power-order", or
// "t3:p1a:fakeout:p2a:secondaries-order" for those that may take its side effects away.
// Those in its accuracy are named so too, "t3:p1a:rockslide:p2b:accuracy-order", with the hit for one
// checked again before a later hit: "t3:p1a:tripleaxel:p2b:hit2:accuracy-check-order". Ties in the
// Damage event, as a Pokémon is about to lose HP, are named after its position, counting
// each Damage event on it in the turn: "t3:hp-loss-p2a#2:effect-order". Ties in the
// DisableMove event, as the turn starts, are named after the Pokémon whose moves are
// checked: "t3:disable-move-p1a:effect-order", and so are those in the TrapPokemon and
// MaybeTrapPokemon events, after the Pokémon worked out for:
// "t3:trap-pokemon-p1a:effect-order", "t3:maybe-trap-pokemon-p1a:effect-order".
// The check for waiting effects (Update) sorts the Pokémon on the field, named as the
// check is, "t3:p1b:fling:effect-order", by position, then each one's own effects, such
// as two volatiles, which can tie too: those are named after the check with a question of
// their own, "t3:p1b:fling:own-effect-order", by effect, so both can tie in one check.
// Future Sight's hit, at the end of a later turn, is named as another use of the move by
// the position its user was in when it used it.
//
// A random target is named after the use it's for: "t3:p1a:bodyslam:target". A move with
// no target chosen, as from the automatic choice, has its foe picked as the choice is
// made. If that foe has fainted or left by the time the move is used, Showdown picks
// again, and keeps the first position as where the move was aimed. Both are named: the
// first pick as the target, the second as "t3:p1a:bodyslam:retarget". A move aimed at
// random that doesn't keep its target, as Outrage without Stalwart, always picks again
// as it's used, and its first pick changes nothing the engine keeps, so only the second
// is named, as the target.
//
// Where a new action goes among those it's tied with in the queue usually decides
// nothing, as the queue is sorted again before the next move. White Herb's event actions
// before 2026.6.17 aren't, so where one goes among another holder's is named after the
// action's moment, counting each one queued: "t3:after-p1a#2:event-place", as how many of
// those tied go ahead of it. When the queue is sorted with them, before a move moved up to
// go next, their tie is named as the moves' is, as an order of positions:
// "t3:after-p1a:event-order".
//
// An order of handlers leaves out those with no position, such as a terrain's or the
// weather's, as the engine does: the field has no Speed, so its handlers never tie with a
// Pokémon's or a side's. A tie between two of the field's own has no name.
//
// A moment is counted whenever it comes up, tied or not. Otherwise a tie early in a turn
// would change the names of later ones. Ties at moments without a name are recorded too,
// by event.
//
// This works by wrapping methods of one battle. Nothing in Showdown is changed.

import type { RollValue, UnnamedTie } from './scenario.ts';
import type { Action, ActiveMove, Battle, Effect, Handler, Pokemon, Side } from './showdown.ts';

/** A move being used. */
interface Use {
  user: string;
  move: string;
  /** "p1a:bulletseed", or "p1a:bulletseed#2" the second time in a turn. */
  name: string;
  /** "hit2" or "after-hits", when that's where it is. */
  stage: string | null;
}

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

/** What to do with the next list that's sorted by speed. */
interface Sorting {
  /** Called before sorting, to count the moments in the list. */
  prepare?: (list: unknown[]) => void;
  /**
   * Called for each group of tied items, once the whole list is in order, with every
   * group that was tied in it.
   */
  tie: (list: unknown[], start: number, end: number, groups: [number, number][]) => void;
}

/** Where a number came from, which decides what the engine is told about it. */
export type Source = 'roll' | 'tie' | 'target';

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

/** Moves aimed at one Pokémon, which a player chooses in doubles. */
const AIMED_AT_ONE = new Set(['normal', 'any', 'adjacentFoe']);

/** Moves whose random target only decides which name the log shows. */
const SPREAD = new Set(['allAdjacent', 'allAdjacentFoes', 'foeSide']);

/** These events are sorted without using speed. */
/** The engine's moment for each event that works out whether a Pokémon is trapped. */
const TRAP_MOMENTS: Record<string, string> = {
  TrapPokemon: 'trap-pokemon',
  MaybeTrapPokemon: 'maybe-trap-pokemon',
};

const UNSORTED = new Set(['Invulnerability', 'TryHit', 'DamagingHit', 'EntryHazard']);

const isPokemon = (x: unknown): x is Pokemon =>
  typeof x === 'object' && x !== null && 'getSlot' in x;
const isSide = (x: unknown): x is Side =>
  typeof x === 'object' && x !== null && 'sideConditions' in x;

/** A position for whatever has an effect. A side's own effects go by its first slot. */
function positionOf(holder: unknown): string | null {
  if (isPokemon(holder)) {
    return holder.getSlot();
  }

  if (isSide(holder)) {
    return `${holder.id}a`;
  }

  return null;
}

const effectId = (effect: Effect) => effect.id.replace(/^(ability|item|move):/, '');

/** A handler as it's written in a tie that has no name. */
const describe = (h: Handler) => `${positionOf(h.effectHolder) ?? 'field'} ${effectId(h.effect)}`;

/** The step of the end of a turn that a handler runs in, by Showdown's number for it. */
const stepOf = (h: Handler) => (h.order ? `end-${h.order}` : 'end');

/** Where each action's Pokémon is. */
const positionsOf = (actions: Action[]) => actions.map(a => a.pokemon?.getSlot() ?? 'field');

/** A sorted list of effects as a roll's value, or null if it can't be written as one. */
function orderOf(handlers: Handler[]): RollValue | null {
  const positions = handlers.map(h => positionOf(h.effectHolder));

  if (positions.some(p => p === null)) {
    return null;
  }

  const order = positions as string[];

  if (new Set(order).size === order.length) {
    return { order };
  }

  // Someone has several of these effects, so positions alone aren't enough.
  return { effect_order: handlers.map((h, i) => [order[i] as string, effectId(h.effect)]) };
}

/** Replaces a method with one that calls `f`, which calls the original. */
function wrap(
  owner: object,
  method: string,
  f: (original: () => unknown, ...args: never[]) => unknown,
) {
  const methods = owner as Record<string, (...args: never[]) => unknown>;
  const original = methods[method];

  if (!original) {
    throw new Error(`Showdown has no ${method}`);
  }

  methods[method] = (...args) => f(() => original.apply(owner, args), ...args);
}

/**
 * The wrapped tie handler reports a list once, however many groups were tied.
 *
 * @remarks
 * Nothing is lost: every named handler records the order of the whole list, which
 * settles every tied group in it.
 */
function once(sorting: Sorting): Sorting {
  let done = false;
  return {
    ...sorting,
    tie: (...args) => {
      if (!done) {
        sorting.tie(...args);
      }

      done = true;
    },
  };
}

/** Whether a handler's holder has a position. */
const placed = (h: Handler) => positionOf(h.effectHolder) !== null;

/**
 * The handlers a roll can name: all but those with no position, such as the field's
 * conditions, or null if one of those is tied.
 *
 * @remarks
 * The field has no Speed, so its conditions only tie with each other, and the engine
 * leaves them out of a roll that settles a tie between the others, as it gives them no
 * position. A roll whose value names them couldn't be told to the engine.
 */
function positioned(handlers: Handler[], groups: [number, number][]): Handler[] | null {
  if (groups.some(([start, end]) => !handlers.slice(start, end).every(placed))) {
    return null;
  }

  return handlers.filter(placed);
}

/** Handlers, such as damage modifiers, as a roll's value: each one's position and effect. */
function effectOrder(handlers: Handler[]): RollValue | null {
  const order = handlers.map(h => [positionOf(h.effectHolder), effectId(h.effect)] as const);

  if (order.some(([position]) => position === null)) {
    return null;
  }

  return { effect_order: order as [string, string][] };
}

/** Names the speed ties and random targets in one battle, as Showdown makes them. */
export class Names {
  named: Record<string, RollValue> = {};

  unnamed: UnnamedTie[] = [];

  source: Source = 'roll';

  #battle: Battle;

  #moment = 'start';

  /** The end-of-turn step being run. */
  #step: string | null = null;

  #uses: Use[] = [];

  #counts = new Map<string, number>();

  #turn = 0;

  #sorting: Sorting | null = null;

  /** The check for waiting effects being run, if one is. */
  #update: UpdateCheck | null = null;

  #shuffled: [number, number][] = [];

  #drew = false;

  /** Actions whose target Showdown picked when the choice was made. */
  #randomTargets = new WeakSet<Action>();

  /** The position each action's target was picked at when the choice was made. */
  #firstPicks = new WeakMap<Action, string>();

  /** The position picked for the target as the last action was resolved. */
  #resolvedPick: string | null = null;

  constructor(battle: Battle) {
    this.#battle = battle;
    this.#watchNumbers();
    this.#watchEvents();
    this.#watchQueue();
    this.#watchMoves();
  }

  /** Starts a new step, and returns what the last one had. */
  take() {
    const { named, unnamed } = this;
    this.named = {};
    this.unnamed = [];
    return { named, unnamed };
  }

  /** Notes that a number was drawn. */
  drew() {
    this.#drew = true;
  }

  #count(what: string): number {
    if (this.#battle.turn !== this.#turn) {
      this.#turn = this.#battle.turn;
      this.#counts.clear();
    }

    const n = (this.#counts.get(what) ?? 0) + 1;
    this.#counts.set(what, n);
    return n;
  }

  /** How many times something will have come up this turn once it comes up again. */
  #peek(what: string): number {
    return (this.#battle.turn === this.#turn ? (this.#counts.get(what) ?? 0) : 0) + 1;
  }

  /** The name for what's happening now, counting it. */
  #now(question: string): string {
    const use = this.#step === null ? this.#uses.at(-1) : undefined;

    if (use) {
      return [use.name, use.stage, question].filter(part => part !== null).join(':');
    }

    const moment = this.#step ?? this.#moment;
    return this.#numbered(moment, question);
  }

  #numbered(moment: string, question: string): string {
    const n = this.#count(`${moment}:${question}`);
    return `${n > 1 ? `${moment}#${n}` : moment}:${question}`;
  }

  #set(name: string, value: RollValue | null, event: string, tied: string[]) {
    const id = `t${this.#battle.turn}:${name}`;

    if (value && !(id in this.named)) {
      this.named[id] = value;
    } else {
      this.unnamed.push({ event: value ? `${event} (${id} again)` : event, order: tied });
    }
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
    const id = `t${this.#battle.turn}:${check.name}`;
    const current = this.named[id];
    const mine = check.pairs;

    if (!current) {
      const first = [...pairs];
      this.#update = { ...check, pairs: first };
      this.named[id] = { effect_order: first };
    } else if (
      mine &&
      'effect_order' in current &&
      current.effect_order === mine &&
      !pairs.some(([position]) => mine.some(([other]) => other === position))
    ) {
      mine.push(...pairs);
    } else {
      this.unnamed.push({ event: `Update (${id} again)`, order: tied });
    }
  }

  #from<T>(source: Source, run: () => T): T {
    const before = this.source;
    this.source = source;

    try {
      return run();
    } finally {
      this.source = before;
    }
  }

  #watchNumbers() {
    const { prng } = this.#battle;
    wrap(prng, 'shuffle', (shuffle, items: never, start: number = 0, end?: number) => {
      this.#shuffled.push([start, end ?? (items as unknown[]).length]);
      return this.#from('tie', shuffle);
    });
    wrap(this.#battle, 'speedSort', (sort, list: never) => {
      const sorting = this.#sorting ?? this.#effectSorting(this.#battle.effect);
      this.#sorting = null;
      sorting.prepare?.(list);
      this.#shuffled = [];
      sort();

      const groups = this.#shuffled;

      for (const [start, end] of groups) {
        sorting.tie(list, start, end, groups);
      }
    });
  }

  /** Runs something whose first sort is handled by `sorting`. */
  #sortingWith(sorting: Sorting, run: () => unknown) {
    this.#sorting = sorting;

    try {
      return run();
    } finally {
      this.#sorting = null;
    }
  }

  /** For a sort made by an ability: Magician and Neutralizing Gas. */
  #effectSorting(effect: Effect): Sorting {
    const holder = this.#battle.effectState.target;
    const user = isPokemon(holder) ? holder.getSlot() : null;
    const name = user && this.#numbered(`${user}:${effectId(effect)}`, 'effect-order');
    return this.#pokemonSorting(name, effect.name);
  }

  #pokemonSorting(name: string | null, event: string): Sorting {
    return {
      tie: list => {
        const order = (list as Pokemon[]).map(p => p.getSlot());

        if (name) {
          this.#set(name, { order }, event, order);
        } else {
          this.unnamed.push({ event, order });
        }
      },
    };
  }

  #watchEvents() {
    const battle = this.#battle;
    wrap(battle, 'eachEvent', (run, event: string) => {
      // Nothing in Champions uses this one, so it isn't a moment.
      if (event === 'BeforeTurn') {
        return this.#sortingWith(this.#pokemonSorting(null, event), run);
      }

      const name = this.#now(EVENT_ORDERS[event] ?? 'effect-order');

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
        return this.#sortingWith(once(this.#pokemonSorting(name, event)), run);
      } finally {
        this.#update = before;
      }
    });

    wrap(battle, 'fieldEvent', (run, event: string) => {
      if (event !== 'Residual') {
        return this.#sortingWith(this.#handlerSorting(event, null), run);
      }

      const before = this.#step;

      try {
        return this.#sortingWith(this.#endOfTurnSorting(), run);
      } finally {
        this.#step = before;
      }
    });

    wrap(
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

        let name: string | null = null;
        const use = this.#uses.at(-1);

        if (event === 'AfterMove' && this.#lastUse) {
          name = `${this.#lastUse.name}:after-move:effect-order`;
        } else if ((event === 'MoveAborted' || event === 'BeforeMove') && isPokemon(target)) {
          // Before a move is used, and once it's stopped there, it's named as the use it
          // would be.
          const slot = (target as Pokemon).getSlot();
          const { id } = effect as Effect;
          const n = this.#peek(`${slot}:${id}`);
          const stage = event === 'BeforeMove' ? 'before-move' : 'move-aborted';
          name = `${n > 1 ? `${slot}:${id}#${n}` : `${slot}:${id}`}:${stage}:effect-order`;
        } else if (event === 'TryMove' && use) {
          // Named after the use, which was counted as it started, as the engine counts it.
          name = `${use.name}:try-move:effect-order`;
        } else if (event === 'TryHitSide' && use) {
          // Named after the use, as for TryMove.
          name = `${use.name}:try-hit-side:effect-order`;
        } else if (event === 'AfterMoveSecondary' && use) {
          // Once an attack's hits are done, named after the use, as for TryMove.
          name = `${use.name}:after-move-secondary:effect-order`;
        } else if (event === 'AfterMega') {
          name = this.#now('effect-order');
        } else if (event === 'AfterUseItem' && isPokemon(target) && (target as Pokemon).isActive) {
          // Named after the item that was used and its user, as Showdown passes the item.
          // Counted here, whether or not anything handles the event, as the engine counts.
          name = this.#afterUseItem((target as Pokemon).getSlot(), effectId(value));
        } else if (event === 'TryEatItem' && isPokemon(target)) {
          // Named after the berry and its eater, as Showdown passes the berry. Counted
          // every time, tied or not, as the engine counts.
          name = this.#tryEatItem((target as Pokemon).getSlot(), effectId(value));
        } else if (event === 'TryHeal' && isPokemon(target) && effect) {
          // Named after the Pokémon to be healed and what heals it, as Showdown passes the
          // effect. Counted every time, tied or not, as the engine counts.
          name = this.#tryHeal((target as Pokemon).getSlot(), effectId(effect));
        } else if (event in STARTING_STAGES && isPokemon(target)) {
          // Named after the Pokémon and what would start on it, as Showdown passes the
          // status or condition. Counted every time, tied or not, as the engine counts.
          const stage = STARTING_STAGES[event] as string;
          name = this.#starting((target as Pokemon).getSlot(), effectId(value), stage);
        } else if (event === 'TryBoost' && isPokemon(target) && effect) {
          // Named after the Pokémon whose stats change and what caused it, as Showdown
          // passes the effect. Counted every time, tied or not, as the engine counts.
          name = this.#tryBoost((target as Pokemon).getSlot(), effectId(effect));
        } else if (event === 'AfterBoost' && isPokemon(target) && effect) {
          // Once the change is made, named the same way, and counted every time too.
          name = this.#afterBoost((target as Pokemon).getSlot(), effectId(effect));
        } else if (event === 'Damage' && isPokemon(target)) {
          // Counted every time, tied or not, as the engine counts.
          name = this.#numbered(`hp-loss-${(target as Pokemon).getSlot()}`, 'effect-order');
        } else if (event === 'DisableMove' && isPokemon(target)) {
          // Counted every time, tied or not, as the engine counts.
          name = this.#numbered(`disable-move-${(target as Pokemon).getSlot()}`, 'effect-order');
        } else if (event in TRAP_MOMENTS && isPokemon(target)) {
          // Counted every time, tied or not, as the engine counts.
          const moment = TRAP_MOMENTS[event] as string;
          name = this.#numbered(`${moment}-${(target as Pokemon).getSlot()}`, 'effect-order');
        } else if (event === 'Update' && this.#update) {
          // One Pokémon's own effects, in the check for waiting effects that runs it on
          // each Pokémon: named after the check.
          name = this.#update.name;
        } else if (event in HIT_ORDERS && use && isPokemon(target) && isPokemon(source)) {
          // Both are Pokémon only in an attack: a stat worked out for anything else, as
          // `getStat` does, has no source.
          const { question, hitIsTarget } = HIT_ORDERS[event] as (typeof HIT_ORDERS)[string];
          const hit = (hitIsTarget ? target : source) as Pokemon;
          let stage = use.stage?.startsWith('hit') ? use.stage : null;

          if (ACCURACY_EVENTS.has(event)) {
            // A move that checks its accuracy again does it before the hit, in the hit
            // loop, once it has counted the hit but before the hit has set the stage.
            const { hit: number } = effect as ActiveMove & { hit?: number };
            stage =
              this.#hitLoop === use && number !== undefined && number > 1 ? `hit${number}` : null;
          }

          name = [use.name, hit.getSlot(), stage, question].filter(Boolean).join(':');
        }

        return this.#sortingWith(this.#handlerSorting(event, name), run);
      },
    );
  }

  /** The name for the effects that react once an item has been used, counting it. */
  #afterUseItem(user: string, item: string): string {
    const n = this.#count(`${user}:${item}:after-use-item`);
    return `${user}:${item}${n > 1 ? `#${n}` : ''}:after-use-item:effect-order`;
  }

  /** The name for the effects that may stop something starting on a Pokémon, counting it. */
  #starting(target: string, what: string, stage: string): string {
    const n = this.#count(`${target}:${what}:${stage}`);
    return `${target}:${what}${n > 1 ? `#${n}` : ''}:${stage}:effect-order`;
  }

  /** The name for the effects that may change a change to a Pokémon's stats, counting it. */
  #tryBoost(target: string, cause: string): string {
    const n = this.#count(`${target}:${cause}:try-boost`);
    return `${target}:${cause}${n > 1 ? `#${n}` : ''}:try-boost:effect-order`;
  }

  /** The name for the effects that react once a Pokémon's stats have changed, counting it. */
  #afterBoost(target: string, cause: string): string {
    const n = this.#count(`${target}:${cause}:after-boost`);
    return `${target}:${cause}${n > 1 ? `#${n}` : ''}:after-boost:effect-order`;
  }

  /** The name for the effects that may change how much a Pokémon is healed, counting it. */
  #tryHeal(target: string, cause: string): string {
    const n = this.#count(`${target}:${cause}:try-heal`);
    return `${target}:${cause}${n > 1 ? `#${n}` : ''}:try-heal:effect-order`;
  }

  /** The name for the effects that may stop a berry being eaten, counting it. */
  #tryEatItem(user: string, item: string): string {
    const n = this.#count(`${user}:${item}:try-eat-item`);
    return `${user}:${item}${n > 1 ? `#${n}` : ''}:try-eat-item:effect-order`;
  }

  #handlerSorting(event: string, name: string | null): Sorting {
    const sorting: Sorting = {
      tie: (list, start, end, groups) => {
        const handlers = list as Handler[];

        if (!name) {
          this.unnamed.push({ event, order: handlers.slice(start, end).map(describe) });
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

        this.#set(name, value, event, handlers.map(describe));
      },
    };
    return name ? once(sorting) : sorting;
  }

  /** Each step of the end of a turn is named by Showdown's number for it. */
  #endOfTurnSorting(): Sorting {
    const names = new Map<string, string>();
    const done = new Set<string>();
    return {
      prepare: list => {
        const handlers = list as Handler[];

        for (const step of new Set(handlers.map(stepOf))) {
          names.set(step, this.#numbered(step, 'effect-order'));
        }

        // Showdown takes effects off the front of this list as it runs them, which is the
        // only sign of which step it's on.
        handlers.shift = () => {
          const next = Array.prototype.shift.call(handlers) as Handler | undefined;

          if (next) {
            this.#step = stepOf(next);
          }

          return next;
        };
      },
      tie: (list, start) => {
        const handlers = list as Handler[];
        const step = stepOf(handlers[start] as Handler);

        if (done.has(step)) {
          return;
        }

        done.add(step);
        const group = handlers.filter(h => stepOf(h) === step);
        this.#set(
          names.get(step) as string,
          orderOf(group),
          `Residual ${step}`,
          group.map(describe),
        );
      },
    };
  }

  /**
   * Moves are sorted again before the first one is used, so their order when choices are
   * made decides nothing.
   */
  #committing = false;

  #actionQuestion(action: Action): string | undefined {
    const question = ACTION_ORDERS[action.order];
    return this.#committing && question === 'move-order' ? undefined : question;
  }

  #watchQueue() {
    const battle = this.#battle;
    wrap(battle.queue, 'sort', sort => {
      const { list } = battle.queue;
      const names = new Map<string, string>();

      for (const action of list) {
        const question = this.#actionQuestion(action);

        if (question && !names.has(question)) {
          names.set(question, this.#now(question));
        }
      }

      const done = new Set<string>();

      const tie = (_: unknown[], start: number, end: number) => {
        const question = this.#actionQuestion(list[start] as Action);

        if (!question) {
          const what = (list[start] as Action).choice;
          this.unnamed.push({ event: `queue ${what}`, order: positionsOf(list.slice(start, end)) });
        } else if (!done.has(question)) {
          done.add(question);
          const order = positionsOf(list.filter(a => this.#actionQuestion(a) === question));
          this.#set(names.get(question) as string, { order }, 'queue', order);
        }
      };

      try {
        return this.#sortingWith({ tie }, sort);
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
    let inserting = false;
    let placing: { name: string; holder: Pokemon } | null = null;
    wrap(battle.queue, 'insertChoice', (run, choices: never) => {
      const before = { inserting, placing };
      const choice = choices as Action | Action[];
      inserting = true;
      placing =
        !Array.isArray(choice) && choice.choice === 'event' && choice.pokemon
          ? { name: this.#numbered(this.#moment, 'event-place'), holder: choice.pokemon }
          : null;

      try {
        return run();
      } finally {
        ({ inserting, placing } = before);
      }
    });
    wrap(battle, 'random', (run, from?: number, to?: number) => {
      if (!inserting) {
        return run();
      }

      const drawn = this.#from('tie', run) as number;

      // `insertChoice` always draws with both bounds, `random(first, last + 1)`, with those
      // tied from `first` up to `last`.
      if (placing && from !== undefined && to !== undefined) {
        const tied = battle.queue.list.slice(from, to - 1);
        const { name, holder } = placing;

        if (tied.some(action => action.pokemon !== holder)) {
          this.#set(name, { number: drawn - from }, 'queue event', positionsOf(tied));
        }
      }

      return drawn;
    });

    wrap(battle.queue, 'resolveAction', (run, choice: never) => {
      // This makes real rolls, such as Quick Claw's, even while inserting.
      const before = inserting;
      inserting = false;
      const action = choice as Action;
      const aimed = Boolean(action.targetLoc);
      const resolving = this.#resolving;
      this.#targetDrawn = false;
      this.#resolvedPick = null;
      this.#resolving = true;

      try {
        const actions = run();

        if (!aimed && this.#targetDrawn) {
          this.#randomTargets.add(action);

          if (this.#resolvedPick !== null) {
            this.#firstPicks.set(action, this.#resolvedPick);
          }
        }

        return actions;
      } finally {
        inserting = before;
        this.#resolving = resolving;
      }
    });

    wrap(battle, 'commitChoices', run => {
      if (!battle.midTurn) {
        this.#moment = 'start';
      }

      this.#committing = true;
      return run();
    });

    wrap(battle, 'runAction', (run, action: Action) => {
      if (action.choice === 'residual') {
        this.#moment = 'end';
      } else if (action.choice === 'beforeTurn') {
        this.#moment = 'start';
      } else if (action.choice === 'runSwitch') {
        this.#moment = 'switch-in';
      } else if (action.pokemon) {
        this.#moment = `after-${action.pokemon.getSlot()}`;
      }

      this.#actionTargetRandom = this.#randomTargets.has(action);
      this.#firstPick = this.#firstPicks.get(action) ?? null;
      return run();
    });

    wrap(battle.actions, 'runSwitch', run => {
      const before = this.#moment;
      this.#moment = 'switch-in';
      const name = this.#now('effect-order');

      try {
        return this.#sortingWith(once(this.#pokemonSorting(name, 'switch-in')), run);
      } finally {
        this.#moment = before;
      }
    });
  }

  #lastUse: Use | null = null;

  #targetDrawn = false;

  #actionTargetRandom = false;

  /** Where the running action's target was picked as the choice was made, if it was. */
  #firstPick: string | null = null;

  /**
   * Whether an action is being worked out, as when choices are made, or when Encore
   * changes a foe's action inside its own move. A target picked then is the action's,
   * named when it's used (`#randomTargets`), not the move being used's.
   */
  #resolving = false;

  /**
   * Where the action whose move is running had its target picked as the choice was made,
   * if the move is aimed there (`#aimedFirstPick`), until the move is used.
   */
  #usedFirstPick: string | null = null;

  /** A target picked before the move it's for has started. */
  #early: { move: string; target: string; spread: boolean } | null = null;

  #setTarget(use: Use, target: string, spread: boolean, question?: string) {
    const id = `t${this.#battle.turn}:${use.name}:${question ?? (spread ? 'shown-target' : 'target')}`;
    // Showdown can pick more than once; the last one counts.
    this.named[id] = { pick: { position: target } };
  }

  /**
   * Names a target Showdown picked again as the move started, `again`: as the move's
   * target, or, if the action's first pick is where the move is aimed, as its second pick,
   * after the first.
   */
  #setPicks(use: Use, again: string, spread: boolean, first: string | null) {
    if (first === null) {
      this.#setTarget(use, again, spread);
    } else {
      this.#setTarget(use, first, false);
      this.#setTarget(use, again, false, 'retarget');
    }
  }

  /**
   * The running action's first pick, if the move is aimed where it was picked: a move
   * aimed at one Pokémon, or one aimed at random that keeps its target, as Showdown's
   * `getTarget` keeps either unless its foe has fainted or left. Others pick again
   * whatever happened, or never use the pick: a spread move's only names a foe, and a move
   * aimed at its user and partners or its own way, as Counter is, isn't aimed at it.
   */
  #aimedFirstPick(user: Pokemon, move: string): string | null {
    const { target: kind, tracksTarget } = this.#battle.dex.moves.get(move);
    const tracks = (tracksTarget ?? false) || user.hasAbility(['stalwart', 'propellertail']);

    if (AIMED_AT_ONE.has(kind) || (kind === 'randomNormal' && tracks)) {
      return this.#firstPick;
    }

    return null;
  }

  /** The use a move stopped before it's used would have been, without counting it. */
  #unusedUse(user: Pokemon, move: string): Use {
    const slot = user.getSlot();
    const n = this.#peek(`${slot}:${move}`);
    const name = n > 1 ? `${slot}:${move}#${n}` : `${slot}:${move}`;
    return { user: slot, move, name, stage: null };
  }

  #watchMoves() {
    const battle = this.#battle;
    wrap(battle, 'getRandomTarget', (run, _user: never, move: string | ActiveMove) => {
      // Champions' Curse picks a foe from inside its own code by the move's name, as
      // `getRandomTarget(source, 'Curse')`, which is named as the move's random target.
      const { id, target: kind } = battle.dex.moves.get(move);
      this.#drew = false;
      const target = this.#from('target', run);

      if (!this.#drew) {
        return target;
      }

      this.#targetDrawn = true;

      if (!isPokemon(target)) {
        return target;
      }

      const use = this.#uses.at(-1);
      const spread = SPREAD.has(kind);

      if (this.#resolving) {
        // `resolveAction` aims the action with its first pick. Working out the action's
        // priority asks `getTarget` again, which picks again for a move aimed at random:
        // those don't change where the action is aimed.
        this.#resolvedPick ??= target.getSlot();
        return target;
      }

      if (use?.move === id) {
        this.#setTarget(use, target.getSlot(), spread);
      } else {
        this.#early = { move: id, target: target.getSlot(), spread };
      }

      return target;
    });

    // A two-turn move called by another, as by Copycat, whose target has fainted, picks
    // a foe's slot at random as it starts charging (`twoturnmove`'s `onStart`). It's
    // named as the move's random target, which it can't have picked too: that needs a
    // foe that hasn't fainted.
    wrap(battle, 'sample', run => {
      const use = this.#uses.at(-1);

      if (battle.effect.id !== 'twoturnmove' || !use) {
        return run();
      }

      const picked = this.#from('target', run);

      if (isPokemon(picked)) {
        this.#setTarget(use, picked.getSlot(), false);
      }

      return picked;
    });

    wrap(battle.actions, 'runMove', (run, move: never, user: Pokemon, targetLoc: number) => {
      // A move can be used inside another one, through Dancer.
      const before = { last: this.#lastUse, early: this.#early, first: this.#usedFirstPick };
      this.#lastUse = null;
      this.#early = null;
      // Showdown's `getTarget` asks for Stalwart as `runMove` starts.
      this.#usedFirstPick = this.#aimedFirstPick(user, move);
      this.#firstPick = null;

      try {
        return run();
      } finally {
        // A move stopped before it's used, as by flinching, has still drawn its random
        // target. It's named as the use it would have been. A move called by another
        // has no id here, and the stand-in for recharging isn't a real move: neither is
        // named.
        const early = this.#early as { move?: string; target: string; spread: boolean } | null;

        // A spread move's foe picked as the choice was made is named the same way, if
        // nothing picked another since, as the engine picks the foe for the `move` line
        // as the move is aimed, before what can stop it. A move aimed at one Pokémon
        // picks nobody there, so its pick isn't named. `useMove` names either otherwise.
        const { id, target: kind } = battle.dex.moves.get(move);
        const chosen =
          this.#actionTargetRandom && SPREAD.has(kind) ? user.getAtLoc(targetLoc) : null;

        if (early?.move !== undefined && battle.dex.moves.get(early.move).exists) {
          const unused = this.#unusedUse(user, early.move);
          const first = early.move === id ? this.#usedFirstPick : null;
          this.#setPicks(unused, early.target, early.spread, first);
        } else if (isPokemon(chosen)) {
          this.#setTarget(this.#unusedUse(user, id), chosen.getSlot(), true);
        }

        this.#lastUse = before.last;
        this.#early = before.early;
        this.#usedFirstPick = before.first;
        this.#actionTargetRandom = false;
      }
    });

    wrap(battle.actions, 'useMove', (run, move: never, user: Pokemon, options?: never) => {
      const { id, target: kind } = battle.dex.moves.get(move);
      const slot = user.getSlot();
      const n = this.#count(`${slot}:${id}`);
      const name = n > 1 ? `${slot}:${id}#${n}` : `${slot}:${id}`;
      const use: Use = { user: slot, move: id, name, stage: null };
      const target = (options as { target?: unknown } | undefined)?.target;

      if (this.#early?.move === id) {
        this.#setPicks(use, this.#early.target, this.#early.spread, this.#usedFirstPick);
      } else if (this.#actionTargetRandom && isPokemon(target)) {
        this.#setTarget(use, target.getSlot(), SPREAD.has(kind));
      }

      this.#actionTargetRandom = false;
      this.#early = null;
      this.#usedFirstPick = null;
      const step = this.#step;
      this.#step = null;
      this.#uses.push(use);

      try {
        return run();
      } finally {
        this.#uses.pop();
        this.#step = step;
        this.#lastUse = use;
      }
    });

    // Future Sight lands at the end of a turn without being used. Its hit is named as a
    // use by the position its user was in when it used it, Showdown's `sourceSlot`, and
    // not after the end-of-turn step it lands in.
    wrap(
      battle.actions,
      'trySpreadMoveHit',
      (run, _targets: never, _user: never, move: never, notActive?: boolean) => {
        const slot = battle.effectState.sourceSlot;

        if (!notActive || slot === undefined) {
          return run();
        }

        const { id } = move as ActiveMove;
        const n = this.#count(`${slot}:${id}`);
        const name = n > 1 ? `${slot}:${id}#${n}` : `${slot}:${id}`;
        const step = this.#step;
        this.#step = null;
        this.#uses.push({ user: slot, move: id, name, stage: null });

        try {
          return run();
        } finally {
          this.#uses.pop();
          this.#step = step;
        }
      },
    );

    wrap(battle.actions, 'hitStepMoveHitLoop', run => {
      const before = this.#hitLoop;
      const use = this.#uses.at(-1) ?? null;
      this.#hitLoop = use;

      try {
        return run();
      } finally {
        this.#hitLoop = before;

        if (use) {
          use.stage = null;
        }
      }
    });

    wrap(
      battle.actions,
      'spreadMoveHit',
      (
        run,
        _targets: never,
        _user: never,
        move: never,
        _data: never,
        secondary: never,
        self: never,
      ) => {
        const use = this.#uses.at(-1);
        const { multihit, hit } = move as ActiveMove & { hit?: number };

        // It's also used for side effects and effects on the user, which aren't hits.
        if (use && !secondary && !self) {
          use.stage = multihit ? `hit${hit ?? 1}` : null;
        }

        const result = run() as [unknown[], unknown];

        // After a hit that did nothing to anyone, Showdown stops without checking.
        if (use && !secondary && !self && result[0].some(d => d !== false)) {
          this.#afterHit = use;
        }

        return result;
      },
    );

    // Showdown checks for waiting effects after each hit, and once more after the last.
    wrap(battle, 'eachEvent', (run, event: string) => {
      const use = this.#uses.at(-1);

      if (event === 'Update' && use) {
        if (this.#afterHit === use) {
          this.#afterHit = null;
        } else if (this.#hitLoop === use) {
          use.stage = 'after-hits';
        }
      }

      return run();
    });
  }

  #afterHit: Use | null = null;

  #hitLoop: Use | null = null;
}
