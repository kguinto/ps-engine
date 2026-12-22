// Turns what `measure.ts` measured into each effect's entry in `parity/exercised.json`:
// the battles that ran it, and which of its code didn't run. Whether that's in any battle
// or only in scenarios is up to the caller, who passes the code that ran.

import { readFileSync } from 'node:fs';

import { hasRun, missedBlocks } from './code-blocks.ts';
import type { Measured, Uses } from './measure.ts';
import type { OutcomesReport } from './outcome-report.ts';

/** How one effect did. Written only with the parts that aren't empty. */
export interface EffectReport extends Uses {
  /** The scenarios written to test it, which subjects.ts fills in. */
  subject_of?: string[];
  /** Callbacks that didn't run at all. */
  not_run?: string[];
  /** For callbacks that did, the code of each block that didn't. */
  missed?: Record<string, string[]>;
  /** The outcomes of its own rolls, which coverage.ts adds for an effect that rolls. */
  outcomes?: OutcomesReport;
}

/** The count of random battles stops here, so that a small change to them doesn't alter the file. */
export const MOST_USES = 20;

/** Every effect, with the battles it ran in and what never ran. */
export function reportEffects({
  callbacks,
  withoutCode = [],
  generation,
  uses,
  ran,
}: Pick<Measured, 'callbacks' | 'generation' | 'uses' | 'ran'> &
  Partial<Pick<Measured, 'withoutCode'>>): Record<string, EffectReport> {
  const texts = new Map([...ran.keys()].map(file => [file, readFileSync(file, 'utf8')]));
  const effects: Record<string, EffectReport> = {};
  const unused: Uses = { scenarios: [], random: 0 };

  const entryFor = (effect: string): EffectReport => {
    const { scenarios, random } = uses.get(effect) ?? unused;
    return { scenarios: scenarios.toSorted(), random: Math.min(random, MOST_USES) };
  };

  for (const { effect, name, place } of callbacks) {
    const entry = effects[effect] ?? entryFor(effect);
    effects[effect] = entry;
    const marks = ran.get(place.file);

    if (marks && hasRun(ran, place)) {
      const text = texts.get(place.file) as string;
      const missed = missedBlocks(text, marks, place, generation).map(block => block.name);

      if (missed.length > 0) {
        (entry.missed ??= {})[name] = missed;
      }
    } else {
      (entry.not_run ??= []).push(name);
    }
  }

  for (const effect of withoutCode) {
    effects[effect] = entryFor(effect);
  }

  return effects;
}
