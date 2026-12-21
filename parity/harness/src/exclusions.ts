// Leaves out the code that `parity/coverage-excluded.toml` says no Champions battle can
// reach. An exclusion that's wrong is reported rather than ignored: one whose code has
// run, or that Showdown no longer has.

import type { EffectReport } from './effect-report.ts';

/** Code that doesn't count, and why. */
export interface Exclusion {
  reason: string;
  /** Whole effects, such as `ability:airlock`. */
  effects: string[];
  /** Single blocks, by their code as it's shown for the effect. */
  blocks: { effect: string; callback: string; code: string }[];
}

/** A copy of `all` without what's excluded, and what's wrong with the exclusions. */
export function exclude(
  all: Record<string, EffectReport>,
  exclusions: Exclusion[],
): { effects: Record<string, EffectReport>; problems: string[] } {
  const effects = structuredClone(all);
  const problems: string[] = [];

  for (const { effect, callback, code } of exclusions.flatMap(e => e.blocks)) {
    const entry = effects[effect];
    const missed = entry?.missed?.[callback];

    if (entry?.missed && missed?.includes(code)) {
      const left = missed.filter(block => block !== code);

      if (left.length > 0) {
        entry.missed[callback] = left;
      } else {
        delete entry.missed[callback];
      }

      if (Object.keys(entry.missed).length === 0) {
        delete entry.missed;
      }
    } else {
      problems.push(`${effect} ${callback} has run this block, or no longer has it: ${code}`);
    }
  }

  for (const effect of exclusions.flatMap(e => e.effects)) {
    const entry = effects[effect];

    if (!entry) {
      problems.push(`there's no ${effect}, or it's excluded twice`);
    } else if (entry.scenarios.length + entry.random > 0) {
      problems.push(`${effect} has run`);
    } else {
      delete effects[effect];
    }
  }

  return { effects, problems };
}
