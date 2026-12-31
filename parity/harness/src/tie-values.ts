// Functions that write a sorted list of handlers or actions as a roll's value, for names.ts.
//
// An order is written as positions, or as each handler's position and effect where one
// holder has several handlers in the list, or the engine settles that event by effect.
// Handlers with no position, such as a terrain's or the weather's, are left out, as the
// engine leaves them out: the field has no Speed, so they never tie with a Pokémon's or a
// side's, and a tie between two of the field's own has no name. A Pokémon off the field has
// no position either, as in the engine: Showdown still sorts its handlers when it's the
// source of an event, such as the user of a Future Sight that lands after it has switched
// out, by the Speed it last had on the field, though it ignores its item and ability there.
// Its handlers are left out too, unless they tie, as they can. Actions go by their
// Pokémon's slot instead, as only team preview's belong to Pokémon on the bench (see
// `positionsOf`). A tie that can't be written as a value is described instead, for the
// unnamed ties.
//
// These are plain functions of Showdown's objects, with no state of their own.

import type { RollValue } from './scenario.ts';
import type { Action, Effect, Handler, Pokemon, Side } from './showdown.ts';

/** Whether something is one of Showdown's Pokémon. */
export const isPokemon = (x: unknown): x is Pokemon =>
  typeof x === 'object' && x !== null && 'getSlot' in x;

const isSide = (x: unknown): x is Side =>
  typeof x === 'object' && x !== null && 'sideConditions' in x;

/**
 * A position for whatever has an effect. A side's own effects go by its first slot.
 *
 * @remarks
 * A Pokémon has one only while it's in one of its side's active slots, fainted or not, as
 * the engine keeps a position for a fainted Pokémon until it's replaced. `getSlot` would give
 * one on the bench its place there, such as `p2c`, which isn't a position on the field.
 */
export function positionOf(holder: unknown): string | null {
  if (isPokemon(holder)) {
    return holder.side.active[holder.position] === holder ? holder.getSlot() : null;
  }

  if (isSide(holder)) {
    return `${holder.id}a`;
  }

  return null;
}

/** An effect's id, without the kind Showdown puts in front of some, such as "item:". */
export const effectId = (effect: Effect) => effect.id.replace(/^(ability|item|move):/, '');

/** Where a handler's holder is, for a tie that has no name. */
function placeOf(holder: unknown): string {
  return positionOf(holder) ?? (isPokemon(holder) ? `${holder.side.id} off-field` : 'field');
}

/** A handler as it's written in a tie that has no name. */
export const describe = (h: Handler) => `${placeOf(h.effectHolder)} ${effectId(h.effect)}`;

/** The step of the end of a turn that a handler runs in, by Showdown's number for it. */
export const stepOf = (h: Handler) => (h.order ? `end-${h.order}` : 'end');

/**
 * Where each action's Pokémon is.
 *
 * @remarks
 * Unlike {@link positionOf}, this keeps `getSlot`, which gives a Pokémon on the bench its
 * place there. An action that a roll names, such as a move, a switch or an event, belongs to
 * a Pokémon in an active slot, so it gets a position on the field anyway. Only team
 * preview's actions belong to Pokémon on the bench, and their ties have no name, so they're
 * written by place in the team, such as `p1d`, as recordings already have them.
 */
export const positionsOf = (actions: Action[]) => actions.map(a => a.pokemon?.getSlot() ?? 'field');

/** A sorted list of effects as a roll's value, or null if it can't be written as one. */
export function orderOf(handlers: Handler[]): RollValue | null {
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

/** Whether a handler's holder has a position. */
const placed = (h: Handler) => positionOf(h.effectHolder) !== null;

/**
 * The handlers a roll can name: all but those with no position, such as the field's
 * conditions or a Pokémon's off the field, or null if one of those is tied.
 *
 * @remarks
 * The field has no Speed, so its conditions only tie with each other, and the engine
 * leaves them out of a roll that settles a tie between the others, as it gives them no
 * position. It does the same with a Pokémon's off the field, which can tie, by the Speed it
 * last had. A roll whose value names them couldn't be told to the engine.
 */
export function positioned(handlers: Handler[], groups: [number, number][]): Handler[] | null {
  if (groups.some(([start, end]) => !handlers.slice(start, end).every(placed))) {
    return null;
  }

  return handlers.filter(placed);
}

/** Handlers, such as damage modifiers, as a roll's value: each one's position and effect. */
export function effectOrder(handlers: Handler[]): RollValue | null {
  const order = handlers.map(h => [positionOf(h.effectHolder), effectId(h.effect)] as const);

  if (order.some(([position]) => position === null)) {
    return null;
  }

  return { effect_order: order as [string, string][] };
}
