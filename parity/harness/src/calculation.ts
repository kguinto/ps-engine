// What a calculation's tracer (damage.ts, speed.ts or accuracy.ts) is given by the main tracer in
// trace.ts, and the small helpers they share.
//
// The main tracer keeps track of where in the log Showdown is, how deep in events it
// is, and which effects did something. A calculation's tracer wraps the Showdown
// methods its calculation goes through, and asks the main tracer for those things
// through `Tracing`, so neither file has to import the other.

import type { CalculationStep, EffectTrace, TraceEvent } from './scenario.ts';
import type { Battle, Pokemon } from './showdown.ts';

/** The parts of a battle that tracing touches, beyond what `showdown.ts` describes. */
export interface Internals {
  log: string[];
  event: { modifier: number } | null;
  sides: { pokemon: Pokemon[] }[];
  field: { pseudoWeather: Record<string, unknown> };
}

/** A battle being traced. */
export type Traced = Battle & Internals;

/** What the main tracer gives a calculation's tracer. */
export interface Tracing {
  battle: Traced;
  /** How deep in events Showdown is: 0 outside any event. */
  depth(): number;
  /** Adds an event, placed before the next line of the log. Its `at` is replaced. */
  push(event: TraceEvent): void;
  /**
   * Runs a call to `runEvent`, collecting what its handlers did instead of adding
   * them as events of their own. Only handlers of that event are collected, not
   * those of events it runs in turn.
   */
  collect<T>(run: () => T): { result: T; effects: EffectTrace[] };
}

/** Replaces a method with one that calls `f`, which calls the original. */
export function wrap(
  owner: object,
  method: string,
  f: (original: (...args: unknown[]) => unknown, args: unknown[]) => unknown,
) {
  const methods = owner as Record<string, (...args: unknown[]) => unknown>;
  const original = methods[method];

  if (!original) {
    throw new Error(`Showdown has no ${method}`);
  }

  methods[method] = (...args) => f((...a) => original.apply(owner, a), args);
}

/** A modifier as Showdown keeps it: in 4096ths. */
export const in4096 = (modifier: number) => Math.trunc(modifier * 4096 + 0.5);

/** A value if it's a number, or null. */
export const asNumber = (value: unknown) => (typeof value === 'number' ? value : null);

/** Whether each step starts where the one before ended, and the last ends at the result. A
 * step that starts from nothing can only be the first. */
export const chains = (steps: CalculationStep[], result: CalculationStep['to']) =>
  steps.every((step, i) => i === 0 || step.from === steps[i - 1]?.to) &&
  steps.at(-1)?.to === result;
