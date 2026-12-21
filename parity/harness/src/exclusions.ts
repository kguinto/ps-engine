// Leaves out the code that `parity/coverage-excluded.toml` says no Champions battle can
// reach. An exclusion that's wrong is reported rather than ignored: one whose code has
// run, or that Showdown no longer has.

import type { EffectReport } from './effect-report.ts';

/** Code that doesn't count, and why. */
export interface Exclusion {
  reason: string;
  /** Whole effects, such as `ability:airlock`. */
  effects: string[];
  /**
   * Single blocks, by their code as it's shown for the effect. With no code, it's the whole
   * callback, which no battle runs.
   */
  blocks: { effect: string; callback: string; code?: string }[];
}

/**
 * What's wrong with the exclusions.
 *
 * @param all - what ran in any battle, random ones included: if one reaches excluded code,
 * the reason for excluding it is wrong
 */
export function exclusionProblems(
  all: Record<string, EffectReport>,
  exclusions: Exclusion[],
): string[] {
  const seen = new Set<string>();
  const problems: string[] = [];

  for (const { effect, callback, code } of exclusions.flatMap(e => e.blocks)) {
    if (code === undefined) {
      if (!all[effect]?.not_run?.includes(callback)) {
        problems.push(`${effect} ${callback} has run, or no longer exists`);
      }
    } else if (!all[effect]?.missed?.[callback]?.includes(code)) {
      problems.push(`${effect} ${callback} has run this block, or no longer has it: ${code}`);
    }
  }

  for (const effect of exclusions.flatMap(e => e.effects)) {
    const entry = all[effect];

    if (!entry) {
      problems.push(`there's no ${effect}`);
    } else if (entry.scenarios.length + entry.random > 0) {
      problems.push(`${effect} has run`);
    } else if (seen.has(effect)) {
      problems.push(`${effect} is excluded twice`);
    }

    seen.add(effect);
  }

  return problems;
}

/**
 * A copy of `all` without what's excluded.
 *
 * @remarks
 * A callback that no scenario runs counts as one thing missed, whatever is in it, so a block
 * excluded inside it is neither counted nor taken off. That's right even if the block is all
 * the callback does, as for Heat Crash and Dynamax: the effect still needs a scenario, and
 * once one runs the callback, nothing is left to count. Only an exclusion of the whole
 * callback takes it off.
 */
export function withoutExcluded(
  all: Record<string, EffectReport>,
  exclusions: Exclusion[],
): Record<string, EffectReport> {
  const effects = structuredClone(all);

  for (const { effect, callback, code } of exclusions.flatMap(e => e.blocks)) {
    const entry = effects[effect];

    if (code === undefined && entry?.not_run) {
      entry.not_run = entry.not_run.filter(name => name !== callback);

      if (entry.not_run.length === 0) {
        delete entry.not_run;
      }
    }

    const missed = entry?.missed;

    // There's nothing to take off if no scenario runs the callback.
    if (missed?.[callback]) {
      missed[callback] = missed[callback].filter(block => block !== code);

      if (missed[callback].length === 0) {
        delete missed[callback];
      }

      if (Object.keys(missed).length === 0) {
        delete entry?.missed;
      }
    }
  }

  for (const effect of exclusions.flatMap(e => e.effects)) {
    delete effects[effect];
  }

  return effects;
}
