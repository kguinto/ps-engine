// Leaves out the code that `parity/coverage-excluded.toml` says no Champions battle can
// reach, or that the maintainer left out for now. An exclusion that's wrong is reported
// rather than ignored: one whose code has run, or that Showdown no longer has. So is one
// that needs something Showdown has never heard of: a test in `xtask` checks that ps-data
// doesn't have it, which a misspelt name would always pass.
//
// An exclusion can also name answers to a roll's question that no battle can give. One of
// those is wrong if any battle gives it. It's also wrong if no call that asks the question
// could have given it, because then the answer can't come up at all and nothing needs
// excluding.

import type { EffectReport } from './effect-report.ts';
import type { Tallies } from './outcome-report.ts';
import type { Answer } from './outcomes.ts';
import type { DataTable, Dex } from './showdown.ts';

/** An answer to one of an effect's rolls that no battle can give. */
export interface ExcludedOutcome {
  /** Such as `item:focusband`, or `engine` for the battle engine's own rolls. */
  effect: string;
  question: string;
  answer: Answer;
}

/** Code that doesn't count, and why. */
export interface Exclusion {
  reason: string;
  /** What would let a battle reach it, such as `item:powerherb`, if ps-data ever had it. */
  needs: string[];
  /** Whole effects, such as `ability:airlock`. */
  effects: string[];
  /**
   * Single blocks, by their code as it's shown for the effect. With no code, it's the whole
   * callback, which no battle runs.
   */
  blocks: { effect: string; callback: string; code?: string }[];
  /** Answers no battle can give. Left out when there are none. */
  outcomes?: ExcludedOutcome[];
}

/** An excluded outcome as text, to find it and to report it. */
export const outcomeKey = ({ effect, question, answer }: ExcludedOutcome) =>
  `${effect} ${question} ${JSON.stringify(answer)}`;

/**
 * What's wrong with the exclusions of outcomes.
 *
 * @param tallies - the outcomes of every battle, random ones included
 */
export function outcomeExclusionProblems(tallies: Tallies, exclusions: Exclusion[]): string[] {
  const seen = new Set<string>();
  const problems: string[] = [];

  for (const outcome of exclusions.flatMap(e => e.outcomes ?? [])) {
    const key = outcomeKey(outcome);
    const tally = tallies.get(outcome.effect)?.get(outcome.question);

    if (!tally?.possible.has(outcome.answer)) {
      problems.push(`${key} can't come up at all, so it needn't be excluded`);
    } else if (tally.any.has(outcome.answer)) {
      problems.push(`${key} has come up`);
    } else if (seen.has(key)) {
      problems.push(`${key} is excluded twice`);
    }

    seen.add(key);
  }

  return problems;
}

/**
 * The blocks missed in a callback, or undefined if there are none.
 *
 * @remarks
 * A method can be called `constructor`, which every object has, so only the report's own count.
 */
const missedIn = (entry: EffectReport | undefined, callback: string) =>
  entry?.missed && Object.hasOwn(entry.missed, callback) ? entry.missed[callback] : undefined;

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
    } else if (!missedIn(all[effect], callback)?.includes(code)) {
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

/** What the exclusions need that Showdown doesn't have, so the name must be wrong. */
export function unknownNeeds({ data }: Pick<Dex, 'data'>, exclusions: Exclusion[]): string[] {
  const tables = new Map<string, DataTable>([
    ['ability', data.Abilities],
    ['item', data.Items],
    ['move', data.Moves],
    ['pokemon', data.Pokedex],
  ]);

  return exclusions
    .flatMap(e => e.needs)
    .filter(need => {
      const [kind = '', id = ''] = need.split(':');
      return !Object.hasOwn(tables.get(kind) ?? {}, id);
    })
    .map(need => `Showdown has no ${need}`);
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
    const blocks = missedIn(entry, callback);

    // There's nothing to take off if no scenario runs the callback.
    if (missed && blocks) {
      missed[callback] = blocks.filter(block => block !== code);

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
