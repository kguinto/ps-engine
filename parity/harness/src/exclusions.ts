// Leaves out the code that `parity/coverage-excluded.toml` says no Champions battle can
// reach. An exclusion that's wrong is reported rather than ignored: one whose code has
// run, or that Showdown no longer has.

import type { Exercised } from './exercised.ts';

/** Code that doesn't count, and why. */
export interface Exclusion {
  reason: string;
  /** Whole effects, such as `ability:airlock`. */
  effects: string[];
  /** Single blocks, by their code as it's shown for the effect. */
  blocks: { effect: string; callback: string; code: string }[];
}

/** Removes what's excluded from `effects`, and returns what's wrong with the exclusions. */
export function exclude(effects: Record<string, Exercised>, exclusions: Exclusion[]): string[] {
  const all = effects;
  const problems: string[] = [];

  for (const { effect, callback, code } of exclusions.flatMap(e => e.blocks)) {
    const entry = all[effect];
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
    const entry = all[effect];

    if (!entry) {
      problems.push(`there's no ${effect}, or it's excluded twice`);
    } else if (entry.scenarios + entry.random > 0) {
      problems.push(`${effect} has run`);
    } else {
      delete all[effect];
    }
  }

  return problems;
}
