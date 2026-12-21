// Turns what `measure.ts` measured into each effect's entry in `parity/exercised.json`:
// how many battles ran it, and which of its code never ran.

import { readFileSync } from 'node:fs';

import { hasRun, missedBlocks } from './code-blocks.ts';
import type { Measured, Uses } from './measure.ts';

/** How one effect did. Written only with the parts that aren't empty. */
export interface EffectReport extends Uses {
  /** Callbacks that never ran at all. */
  not_run?: string[];
  /** For callbacks that did, the code of each block that never ran. */
  missed?: Record<string, string[]>;
}

/** Counts stop here, so that a small change to the battles doesn't alter the file. */
const MOST_USES = 20;

/** Every effect, with how many battles it ran in and what never ran. */
export function reportEffects({
  callbacks,
  generation,
  uses,
  ran,
}: Measured): Record<string, EffectReport> {
  const texts = new Map([...ran.keys()].map(file => [file, readFileSync(file, 'utf8')]));
  const effects: Record<string, EffectReport> = {};

  for (const { effect, name, place } of callbacks) {
    const { scenarios, random } = uses.get(effect) ?? { scenarios: 0, random: 0 };
    const entry = effects[effect] ?? {
      scenarios: Math.min(scenarios, MOST_USES),
      random: Math.min(random, MOST_USES),
    };
    effects[effect] = entry;
    const marks = ran.get(place.file);

    if (marks && hasRun(ran, place)) {
      const missed = missedBlocks(texts.get(place.file) as string, marks, place, generation);

      if (missed.length > 0) {
        (entry.missed ??= {})[name] = missed;
      }
    } else {
      (entry.not_run ??= []).push(name);
    }
  }

  return effects;
}
