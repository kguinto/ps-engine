// Finds names of ties and random targets that a battle uses more than once.
//
// The engine is given these answers by name, so a name used twice would be ambiguous: it
// couldn't tell which answer is meant. That would be a mistake in names.ts, so recording a
// battle fails on one (record.ts), and so does `cargo xtask harness check` (check.ts).
//
// Within a step, names.ts keeps the first answer and lists the next as an unnamed tie
// marked "again". Across steps nothing is marked, so the names themselves are compared.

import type { Step } from './scenario.ts';

/** Each repeated use of a name in a battle, as text that says which name and step. */
export function repeatedNames(steps: Pick<Step, 'named' | 'unnamed'>[]): string[] {
  const seen = new Set<string>();
  const repeated: string[] = [];

  for (const [i, { named, unnamed }] of steps.entries()) {
    for (const name of Object.keys(named)) {
      if (seen.has(name)) {
        repeated.push(`${name} is used twice, again in step ${i}`);
      }

      seen.add(name);
    }

    for (const { event } of unnamed) {
      if (event.endsWith(' again)')) {
        repeated.push(`a name is used twice in step ${i}: ${event}`);
      }
    }
  }

  return repeated;
}
