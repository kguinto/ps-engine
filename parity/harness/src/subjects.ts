// Notes which scenarios are about each effect, from the scenarios' own `subjects`.
//
// Running isn't enough to tell: an ability can run in a scenario only because a Pokémon in
// it happens to have it. So a scenario names the effects it's written to test. A name is
// reported if it's wrong: an effect that doesn't run in that scenario, or that isn't
// counted at all. Effects are only counted on the newest version of Showdown, so a scenario
// for an older patch can't name one: it isn't played there, so that's reported too.

import type { EffectReport } from './effect-report.ts';

/**
 * A copy of `all` where each effect says which scenarios are about it, and what's wrong with
 * the names scenarios give.
 *
 * @param subjects - the effects each scenario names, by the scenario's name
 */
export function withSubjects(
  all: Record<string, EffectReport>,
  subjects: Map<string, string[]>,
): { effects: Record<string, EffectReport>; problems: string[] } {
  const effects = structuredClone(all);
  const problems: string[] = [];

  for (const [scenario, names] of subjects) {
    for (const name of new Set(names)) {
      const entry = effects[name];

      if (!entry) {
        problems.push(`${scenario} names ${name}, which isn't an effect with code that counts`);
      } else if (!entry.scenarios.includes(scenario)) {
        problems.push(`${scenario} names ${name}, which doesn't run in it on the newest Showdown`);
      } else {
        entry.subject_of = [...(entry.subject_of ?? []), scenario].toSorted();
      }
    }
  }

  return { effects, problems };
}
