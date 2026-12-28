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
//
// The parts that do it each have a file: tie-sorting.ts catches the shuffles in each sort by
// speed, event-ties.ts and end-of-turn-ties.ts name those of events, queue-ties.ts those of
// the action queue and White Herb's event actions, random-targets.ts the random targets, and
// move-uses.ts follows the moves being used. They share where the battle is (moments.ts) and
// what has been named (named-rolls.ts). This file builds them and wraps the battle in the
// order the parts have always gone on, which matters where two wrap one method.

import { EventTies } from './event-ties.ts';
import { Moments } from './moments.ts';
import { MoveUses } from './move-uses.ts';
import { NamedRolls } from './named-rolls.ts';
import type { Source } from './named-rolls.ts';
import { QueueTies } from './queue-ties.ts';
import { RandomTargets } from './random-targets.ts';
import type { RollValue, UnnamedTie } from './scenario.ts';
import type { Battle } from './showdown.ts';
import { TieSorting } from './tie-sorting.ts';

/** Names the speed ties and random targets in one battle, as Showdown makes them. */
export class Names {
  #rolls: NamedRolls;

  #targets: RandomTargets;

  constructor(battle: Battle) {
    const moments = new Moments(battle);
    this.#rolls = new NamedRolls(battle);
    this.#targets = new RandomTargets(battle, moments, this.#rolls);
    const sorting = new TieSorting(battle, moments, this.#rolls);
    // In this order: `eachEvent` is wrapped by the events' part and then by the moves',
    // whose wrapper has to run outside, and the rest keep the order they've always had.
    sorting.watch();
    new EventTies(battle, moments, this.#rolls, sorting).watch();
    new QueueTies(battle, moments, this.#rolls, sorting, this.#targets).watch();
    this.#targets.watch();
    new MoveUses(battle, moments, this.#targets).watch();
  }

  /** Each named tie or target in the current step, by its name with the turn. */
  get named(): Record<string, RollValue> {
    return this.#rolls.named;
  }

  /** Ties in the current step that couldn't be named, or whose name was already used. */
  get unnamed(): UnnamedTie[] {
    return this.#rolls.unnamed;
  }

  /** Where the number being drawn now comes from. */
  get source(): Source {
    return this.#rolls.source;
  }

  /** Starts a new step, and returns what the last one had. */
  take() {
    return this.#rolls.take();
  }

  /** Notes that a number was drawn. */
  drew() {
    this.#targets.drew();
  }
}
