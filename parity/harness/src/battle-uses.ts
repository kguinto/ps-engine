// Watches what a battle uses of its Pokémon that a replacement could change, and says where a copy
// of it with other moves and abilities uses something else. team-trial.ts counts those, so that
// legal-search.ts can prefer copies with fewer, and kept-code.ts writes a note about any that are
// left.
//
// A filler raises its user's stats, and which ones is all that sets most fillers apart. The
// battle's outline (battle-outline.ts) leaves that out, since most of the time nothing uses them.
// But where something does, another filler can hide what a scenario shows. With Amnesia in place of
// Nasty Plot, a second hit that's meant to be stronger can do less damage than the first. With Rest
// in its place, there's no boost left for Curious Medicine to reset. An ability can hide something
// too: Thick Fat halves the Fire moves that Flash Fire is meant to strengthen.
//
// So this doesn't list which moves and abilities are safe. It watches the battle itself for:
// - **Hits:** the stage of each stat that a damage calculation reads, whichever that is for the
//   move, and of accuracy and evasion where a move can miss. Showdown reads a stage as 0 where a
//   critical hit ignores it, so that isn't a difference, unless the boost it ignored is gone.
// - **Abilities in hits:** those that change anything while a hit's accuracy or damage is worked
//   out, even if the damage comes out the same.
// - **Immunities set aside:** whether the target's types alone would have blocked each hit, as
//   Ghost blocks Fighting. A hit only gets that far past such an immunity if something set it
//   aside, such as Scrappy or Foresight, and then the log looks the same whatever the target is.
//   So a replacement that changes this has lost what such a scenario shows, and team-trial.ts
//   refuses it rather than noting it.
// - **Resets, copies, swaps and Baton Pass:** whether each Pokémon has raised or lowered stats for
//   them to act on. By how much, and mostly which, doesn't matter for that.
// - **Healing:** whether a move restored its user's HP, as Recover does in place of a filler once
//   its user is hurt.
// - **Order:** the priority and Speed stage that each move or switch is queued with, which decide
//   who moves first. The outline has the order itself, but not why: with Dragon Dance in place of
//   a filler, a Pokémon at +2 can move first after Simple Beam has ended Unburden whether or not
//   the beam worked, and the order looks the same. Only the stage is read, not the Speed that
//   Showdown worked out with it: a stand-in species may only come close to the Speed it replaces
//   (legal-variants.ts), so that would differ for every stand-in. A change to Speed with no stage,
//   such as from a new ability or item (Choice Scarf, Iron Ball, Quick Feet, Unburden) or a
//   stand-in's base Speed, isn't seen, so the move order has to be read for those.
//
// What an ability does outside a hit isn't watched, as the log shows it.

import type { Traced } from './calculation.ts';
import { wrapCall } from './method-wrap.ts';
import type { Battle, Effect, Pokemon } from './showdown.ts';

/** One use of something of a Pokémon's. */
export interface BattleUse {
  /** Its side. */
  side: number;
  /** Its place in the team as it was entered. */
  member: number;
  /** The stat, `boosts` for how many stats a hit counts as raised, `changes` for whatever acts on
   * all its stat changes, `ability` for a hit, `healing` for a move it used, `immunity` for a
   * hit on it, or `order` for what a move or switch it was queued for was worked out with. */
  what: string;
  /** What was used: a stage, a count of raised stats, which ways its stats were changed, the
   * ability if it did anything, whether it was healed, the hit's type and whether its own types
   * block that, or the action with each priority and Speed stage it was queued with. */
  used: string;
  /** Whether its stats were changed at all, even if that was ignored. */
  changed: boolean;
}

/** An effect's code for an event, as Showdown lists it for one call. */
interface Handling {
  callback?: unknown;
  effect: Effect;
  effectHolder: unknown;
}

/** What Showdown queues for one Pokémon, as far as the order of a turn needs. */
interface Action {
  choice: string;
  pokemon?: Pokemon;
  /**
   * Set when it's queued, and for a move each time its speed is worked out. Showdown gives a
   * switch none, so the key uses `priority ?? 0`.
   */
  priority?: number;
}

/** A place where the copy uses something else. */
export interface ChangedUse {
  /** The use in the battle. */
  before: BattleUse;
  /** The copy's use in its place, or null if it has none. */
  after: BattleUse | null;
}

/** Which stats a swap is for, if its log line says, as Guard Swap's does. */
const swapped = (details: unknown): string[] | null =>
  typeof details === 'string' && !details.startsWith('[') ? details.split(', ') : null;

/** The stat changes in what an event relays, if that's what it is, since Unaware sets those in
 * place. A stat it adds as 0 is no change. */
const stagesIn = (relayed: unknown) =>
  relayed && typeof relayed === 'object'
    ? JSON.stringify(
        Object.entries(relayed).filter(([, stage]) => typeof stage === 'number' && stage !== 0),
      )
    : '';

/** A stage as people write it. */
const signed = (stage: number) => (stage > 0 ? `+${stage}` : String(stage));

/**
 * Watches a battle that's about to start.
 *
 * @param members - how many of each side's Pokémon to watch: those that the scenario had
 * @returns the uses, added to as the battle goes on
 */
export function watchBattleUses(battle: Battle, members: readonly number[]): BattleUse[] {
  const uses: BattleUse[] = [];
  const watched = new Map<unknown, { side: number; member: number }>(
    battle.sides.flatMap(({ pokemon }, side) =>
      pokemon.slice(0, members[side]).map((p, member) => [p, { side, member }] as const),
    ),
  );
  // How many damage calculations are under way: one can start another.
  const damage = { hits: 0 };
  // The abilities that have changed the hit being worked out, by who has them.
  let acting: Map<unknown, string> | null = null;
  // Whose own move has healed it.
  const healed = new Set<unknown>();

  const useStage = (pokemon: Pokemon, stat: string, stage = pokemon.boosts[stat] ?? 0) => {
    const who = watched.get(pokemon);

    if (who) {
      const changed = (pokemon.boosts[stat] ?? 0) !== 0;
      uses.push({ ...who, what: stat, used: signed(stage), changed });
    }
  };

  const useChanges = (pokemon: Pokemon, stats: string[] | null = null) => {
    const who = watched.get(pokemon);

    if (who) {
      const stages = Object.entries(pokemon.boosts)
        .filter(([stat]) => stats?.includes(stat) ?? true)
        .map(([, stage]) => stage);
      const ways = [
        ...(stages.some(stage => stage > 0) ? ['raised'] : []),
        ...(stages.some(stage => stage < 0) ? ['lowered'] : []),
      ];
      const used = ways.join(' and ') || 'unchanged';
      uses.push({ ...who, what: 'changes', used, changed: ways.length > 0 });
    }
  };

  /** Works out part of a hit, and notes which abilities changed it. */
  const withAbilities = (run: () => unknown) => {
    const outer = acting;
    const own = new Map<unknown, string>();
    acting = own;

    let result;

    try {
      result = run();
    } finally {
      acting = outer;
    }

    // Showdown also asks for the damage of a move that does none, and gets nothing.
    for (const [pokemon, who] of result === undefined ? [] : watched) {
      if ((pokemon as Pokemon).isActive) {
        const used = own.get(pokemon) ?? 'nothing';
        uses.push({ ...who, what: 'ability', used, changed: false });
      }
    }

    return result;
  };

  /** An ability's code, watched for whether it changes the hit. */
  const watchAbility = (run: (...args: unknown[]) => unknown, { effect, effectHolder }: Handling) =>
    function watch(this: unknown, ...args: unknown[]) {
      const { event } = battle as Traced;
      const [relayed] = args;
      const before = { modifier: event?.modifier, stages: stagesIn(relayed) };
      const result = run.apply(this, args);

      if (
        event?.modifier !== before.modifier ||
        (result !== undefined && result !== relayed) ||
        stagesIn(relayed) !== before.stages
      ) {
        acting?.set(effectHolder, effect.id);
      }

      return result;
    };

  // Only abilities' code is wrapped, and only during a hit: kept-code.ts also watches this battle
  // with outcomes.ts, which tells effects by their code.
  wrapCall(battle, 'findEventHandlers', find => {
    const handlers = find() as Handling[];

    for (const handler of acting ? handlers : []) {
      if (typeof handler.callback === 'function' && handler.effect.effectType === 'Ability') {
        handler.callback = watchAbility(
          handler.callback as (...args: unknown[]) => unknown,
          handler,
        );
      }
    }

    return handlers;
  });
  wrapCall(
    battle.actions,
    'getDamage',
    (
      getDamage,
      user: Pokemon,
      target: Pokemon,
      move: { type?: string; category?: string } | number | string,
    ) => {
      // A hit on one that only fills the team, or from one, has no counterpart.
      const counts = watched.has(user) && watched.has(target);
      const who = watched.get(target);

      // Showdown also works out damage of a set amount, which has no type, and of a status move,
      // which does none.
      const hit = typeof move === 'object' && move.category !== 'Status' ? move.type : undefined;

      if (counts && who && hit && hit !== '???') {
        const blocked = battle.dex.getImmunity(hit, target) ? 'not blocked' : 'blocked';
        uses.push({ ...who, what: 'immunity', used: `${hit}: ${blocked}`, changed: false });
      }

      damage.hits += counts ? 1 : 0;

      try {
        return counts ? withAbilities(getDamage) : getDamage();
      } finally {
        damage.hits -= counts ? 1 : 0;
      }
    },
  );
  wrapCall(
    battle.actions,
    'hitStepAccuracy',
    (check, targets: Pokemon[], user: Pokemon, move: { accuracy: number | true }) => {
      for (const target of move.accuracy === true ? [] : targets) {
        if (watched.has(user) && watched.has(target)) {
          useStage(user, 'accuracy');
          useStage(target, 'evasion');
        }
      }

      const counts =
        move.accuracy !== true && [user, ...targets].every(pokemon => watched.has(pokemon));
      return counts ? withAbilities(check) : check();
    },
  );

  for (const pokemon of battle.sides.flatMap(side => side.pokemon)) {
    wrapCall(pokemon, 'calculateStat', (calculate, stat: string, stage: number) => {
      if (damage.hits > 0) {
        useStage(pokemon, stat, stage);
      }

      return calculate();
    });
    // Moves whose power depends on Speed, such as Gyro Ball, or on boosts, such as Stored Power.
    wrapCall(pokemon, 'getStat', (get, stat: string) => {
      if (damage.hits > 0) {
        useStage(pokemon, stat);
      }

      return get();
    });
    wrapCall(pokemon, 'positiveBoosts', count => {
      const total = count() as number;
      const who = watched.get(pokemon);

      if (who && damage.hits > 0) {
        uses.push({ ...who, what: 'boosts', used: String(total), changed: total !== 0 });
      }

      return total;
    });
    wrapCall(pokemon, 'clearBoosts', clear => {
      useChanges(pokemon);
      return clear();
    });
    // Baton Pass, and Transform.
    wrapCall(pokemon, 'copyVolatileFrom', (copy, from: Pokemon, cause: unknown) => {
      if (cause !== 'shedtail') {
        useChanges(from);
      }

      return copy();
    });
    wrapCall(pokemon, 'transformInto', (transform, into: Pokemon) => {
      useChanges(into);
      return transform();
    });
  }

  // Showdown works out a queued action's priority and speed when it's queued, and again for those
  // still waiting after each action, so how many times depends on what else happens in the turn.
  // So each move or switch a Pokémon is queued for gets one use, holding every different priority
  // and Speed stage it was worked out with, rather than one for each time. Two battles that go the
  // same way queue the same moves and switches in the same order, so these line up one by one.
  // Only those chosen at the start of a turn count, not a switch in the middle of one, as after a
  // faint or U-turn: a full team can add one of those where the scenario's side had nobody left to
  // switch in, which would put the rest out of line.
  const queued = new WeakMap<Action, { use: BattleUse; ways: Set<string> }>();
  wrapCall(battle, 'getActionSpeed', (get, action: Action) => {
    const result = get();
    const { pokemon } = action;
    const who = pokemon && watched.get(pokemon);

    if (pokemon && who && ['move', 'switch'].includes(action.choice)) {
      let now = queued.get(action);

      if (!now) {
        now = { use: { ...who, what: 'order', used: '', changed: false }, ways: new Set() };
        queued.set(action, now);
        uses.push(now.use);
      }

      const stage = pokemon.boosts['spe'] ?? 0;
      now.ways.add(`${action.choice} at priority ${action.priority ?? 0}, Speed ${signed(stage)}`);
      now.use.used = [...now.ways].toSorted().join('; ');
      now.use.changed ||= stage !== 0;
    }

    return result;
  });
  wrapCall(battle.actions, 'useMove', (use, _move: unknown, user: Pokemon) => {
    healed.delete(user);
    const result = use();
    const who = watched.get(user);

    if (who) {
      const used = healed.has(user) ? 'healed' : 'not healed';
      uses.push({ ...who, what: 'healing', used, changed: false });
    }

    return result;
  });
  wrapCall(
    battle,
    'heal',
    (heal, _hp: unknown, on?: Pokemon, by?: Pokemon | null, from?: Effect | string | null) => {
      // What Showdown takes them to be when they're left out.
      const event = (battle as Traced).event as { target?: Pokemon; source?: Pokemon } | null;
      const [target, source] = [on ?? event?.target, by ?? event?.source];
      const result = heal();
      const cause = from ?? battle.effect;

      if (result && target === source && typeof cause === 'object' && cause.effectType === 'Move') {
        healed.add(target);
      }

      return result;
    },
  );

  // These change stages without a method of their own, and say so just afterwards. What they did
  // leaves the same stats changed, on one of the Pokémon named or the other.
  wrapCall(battle, 'add', (add, kind: unknown, one: Pokemon, other: Pokemon, details: unknown) => {
    if (['-copyboost', '-swapboost', '-invertboost'].includes(String(kind))) {
      useChanges(one, swapped(details));
      useChanges(other, swapped(details));
    }

    return add();
  });
  return uses;
}

/** Where a copy of a battle uses something else than the battle did, matching each Pokémon's uses
 * of each thing in order. */
export function changedUses(before: BattleUse[], after: BattleUse[]): ChangedUse[] {
  const left = new Map<string, BattleUse[]>();
  const keyOf = ({ side, member, what }: BattleUse) => `${side} ${member} ${what}`;

  for (const use of after) {
    left.set(keyOf(use), [...(left.get(keyOf(use)) ?? []), use]);
  }

  return before.flatMap(use => {
    const now = left.get(keyOf(use))?.shift() ?? null;
    const same = now?.used === use.used && (now.changed || !use.changed);
    return same ? [] : [{ before: use, after: now }];
  });
}

/** Stats as notes write them. */
const STATS: Record<string, string> = {
  atk: 'Attack',
  def: 'Defense',
  spa: 'Special Attack',
  spd: 'Special Defense',
  spe: 'Speed',
};

/**
 * Notes about those places, for whoever reads the copy, each said once.
 *
 * @param nameOf - the name of the Pokémon, as the copy has it
 */
export function useNotes(others: ChangedUse[], nameOf: (use: BattleUse) => string): string[] {
  const notes = others.map(({ before, after }) => {
    const name = nameOf(before);
    const { what, used } = before;

    if (what === 'healing') {
      return `a filler heals: ${name}'s move left it ${after?.used ?? 'alone'}, where it was ${used}`;
    }

    if (what === 'immunity') {
      return (
        `a replacement changes an immunity that was set aside: ${name} takes ` +
        `${after?.used ?? 'no such hit'}, where it took ${used}`
      );
    }

    if (what === 'ability') {
      return (
        `an ability changes a hit: ${name}'s is ${after?.used ?? 'nothing'}, ` +
        `where it was ${used}`
      );
    }

    if (what === 'order') {
      return (
        `a replacement changes what decides who moves first: ${name}'s action is ` +
        `${after?.used ?? 'not there'}, where it was ${used}`
      );
    }

    if (what === 'changes') {
      return (
        `a filler changes what there is to reset, copy or pass on: ` +
        `${name}'s stats are ${after?.used ?? 'unchanged'}, where they were ${used}`
      );
    }

    const stat = STATS[what] ?? what;
    const ignored = after?.used === used ? ', and the change that was ignored is gone' : '';
    return (
      `a filler changes a stat that a hit uses: ` +
      `${name}'s ${stat} is at ${after?.used ?? 'nothing'}, where it was at ${used}${ignored}`
    );
  });
  return [...new Set(notes)];
}
