// Names the speed ties and random targets in a battle, the way the engine does.
//
// Showdown breaks ties by shuffling whatever was tied, often where the order can't
// matter. The engine only rolls for ties that matter, so the two can't share one list
// of numbers for them. Instead, each order is recorded under the engine's name for that
// moment, such as "t3:after-p2a:move-order", and given to the engine by name. Random
// targets work the same way. This works by wrapping methods of one battle. Nothing in
// Showdown is changed.
//
// The parts that do it each have a file, whose opening comment gives the formats of the
// names it makes:
//
// - tie-sorting.ts catches the shuffles in each sort by speed and hands each tie to the part
//   that announced that sort.
// - event-ties.ts names the ties between events' handlers, by the move, hit or Pokémon
//   each event is about, and end-of-turn-ties.ts those at the end of a turn, step by step.
// - queue-ties.ts names those of the action queue and where White Herb's event actions go,
//   and keeps the moment of the turn.
// - random-targets.ts names the random targets and retargets.
// - move-uses.ts follows the moves being used, and their hits, which the names of ties in
//   a use are made from.
//
// They share where the battle is and how often each thing has come up this turn
// (moments.ts), what has been named in the step (named-rolls.ts), and how an order is
// written as a value (tie-values.ts). Counting a moment whenever it comes up, tied or not,
// keeps a tie early in a turn from changing the names of later ones.
//
// This file builds the parts and has each wrap the battle, in this order: tie-sorting.ts,
// event-ties.ts, queue-ties.ts, random-targets.ts, move-uses.ts. The order matters where two
// wrap one method, since the later wrapper runs outside (method-wrap.ts): move-uses.ts wraps
// `eachEvent` after event-ties.ts, so it sets the stage after a move's hits before
// event-ties.ts names the check that follows them. Each other method has one wrapper:
// queue-ties.ts and move-uses.ts call random-targets.ts's hooks from theirs rather than wrap
// the same methods again. The recorder's other watchers go on after all of these.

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
