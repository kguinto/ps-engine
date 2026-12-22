// Turns what `measure.ts` measured in some of the scenarios into what `coverage.ts` writes:
// each effect's report, the battle engine's by class, and the outcomes of the battle engine's
// own rolls. `coverage.ts` makes one from every scenario, for `parity/exercised.json`, and one
// from only the scenarios the engine matches, for `parity/verified.json`.
//
// Both are made the same way, so that one can be read as the other: an effect is verified when
// its entry from the matching scenarios is what a complete entry from all of them would be.
// What's excluded is left out of both, and the battle engine's code that's about one effect
// counts towards that effect in both (engine-effects.ts).
//
// Which scenarios name an effect as a subject is checked against all of them. A name that's
// wrong for the matching ones is wrong for all of them too, so it's only reported once.

import { readFileSync } from 'node:fs';

import { missedBlocks } from './code-blocks.ts';
import type { EffectReport } from './effect-report.ts';
import { reportEffects } from './effect-report.ts';
import { ENGINE } from './engine-code.ts';
import { countTowardsEffects } from './engine-effects.ts';
import { withoutExcluded } from './exclusions.ts';
import type { Exclusion } from './exclusions.ts';
import type { Measured, Uses } from './measure.ts';
import { reportOutcomes } from './outcome-report.ts';
import type { OutcomesReport, SeenIn, Tallies } from './outcome-report.ts';
import { ENGINE as ENGINE_ROLLS } from './outcomes.ts';
import { withSubjects } from './subjects.ts';

/** How one of the battle engine's classes did. Which scenarios ran it isn't kept: they all do. */
export interface EngineReport extends Pick<EffectReport, 'not_run' | 'missed'> {
  /** How many methods it has, excluded ones too. */
  methods: number;
  /**
   * Where each block in `missed` is, as `start-end` in characters from the start of its method,
   * in the same order. Only when asked for.
   */
  spans?: Record<string, string[]>;
}

/** What some of the scenarios run. */
export interface ScenarioReport {
  /** Every effect that's counted, whether or not these scenarios run it. */
  effects: Record<string, EffectReport>;
  /** Showdown's battle engine, by class, such as `pokemon`. */
  engine: Record<string, EngineReport>;
  /** The outcomes of the battle engine's own rolls. */
  outcomes: OutcomesReport;
  /** What's wrong with the scenarios' subjects. */
  problems: string[];
}

/** What a report is made from. */
export interface ScenarioMeasures extends Pick<
  Measured,
  'callbacks' | 'withoutCode' | 'engine' | 'generation'
> {
  /** The code that ran in the scenarios counted. */
  ran: Measured['ran'];
  /** The battles each effect ran in. Only the scenarios counted are used. */
  uses: Map<string, Uses>;
  /** The rolls' outcomes, in every battle. */
  tallies: Tallies;
  /** Which battles' answers count as seen. */
  seenIn: SeenIn;
  /** The effects each scenario counted names as its subjects. */
  subjects: Map<string, string[]>;
  excluded: Exclusion[];
  /** Whether to say where each block of the battle engine's that's missed is. */
  spans?: boolean;
}

/** Only these scenarios' uses of each effect, with no random battles. */
export function usesIn(uses: Map<string, Uses>, scenarios: Set<string>): Map<string, Uses> {
  return new Map(
    [...uses].map(([effect, { scenarios: all }]) => [
      effect,
      { scenarios: all.filter(name => scenarios.has(name)), random: 0 },
    ]),
  );
}

/** What the scenarios that were measured run, and what's wrong with their subjects. */
export function reportScenarios({
  callbacks,
  withoutCode,
  engine: methods,
  generation,
  ran,
  uses,
  tallies,
  seenIn,
  subjects,
  excluded,
  spans = false,
}: ScenarioMeasures): ScenarioReport {
  const { effects: withNames, problems } = withSubjects(
    withoutExcluded(reportEffects({ callbacks, withoutCode, generation, uses, ran }), excluded),
    subjects,
  );
  const outcomeReports = reportOutcomes(
    tallies,
    excluded.flatMap(e => e.outcomes ?? []),
    seenIn,
  );
  const excludedEffects = new Set(excluded.flatMap(e => e.effects));

  for (const [effect, outcomes] of outcomeReports) {
    const entry = withNames[effect];

    if (entry) {
      entry.outcomes = outcomes;
    } else if (effect !== ENGINE_ROLLS && !excludedEffects.has(effect)) {
      throw new Error(`${effect} rolls, but has no entry`);
    }
  }

  const engineReports = countTowardsEffects(
    reportEffects({ callbacks: methods, generation, uses, ran }),
    withNames,
    excluded,
    { engine: methods, generation, ran },
  );
  const engine = Object.fromEntries(
    Object.entries(engineReports).map(([name, { not_run, missed }]) => {
      const where = spans && missed && spansOf(name, missed, { engine: methods, generation, ran });
      return [
        name.slice(ENGINE.length),
        {
          methods: methods.filter(m => m.effect === name).length,
          ...(not_run && { not_run }),
          ...(missed && { missed }),
          ...(where && { spans: where }),
        },
      ];
    }),
  );
  return {
    // What's excluded among the battle engine's blocks that have just been moved to an effect.
    effects: withoutExcluded(withNames, excluded),
    engine,
    outcomes: outcomeReports.get(ENGINE_ROLLS) ?? {},
    problems,
  };
}

/**
 * Where each of a class's missed blocks is, by method, from the start of the method. A block's
 * name can't tell a block that grew from one that moved, and this can.
 *
 * @param part - the class, such as `engine:pokemon`
 * @param missed - its blocks that are missed, by method, as reported
 */
function spansOf(
  part: string,
  missed: Record<string, string[]>,
  { engine, generation, ran }: Pick<Measured, 'engine' | 'generation' | 'ran'>,
): Record<string, string[]> {
  const spans: Record<string, string[]> = {};
  const texts = new Map([...ran.keys()].map(file => [file, readFileSync(file, 'utf8')]));

  for (const { effect, name, place } of engine) {
    const names = effect === part && Object.hasOwn(missed, name) ? missed[name] : undefined;
    const marks = ran.get(place.file);
    const text = texts.get(place.file);

    if (names && marks && text !== undefined) {
      const blocks = missedBlocks(text, marks, place, generation);
      spans[name] = names.map(block => {
        const found = blocks.find(b => b.name === block);

        if (!found) {
          throw new Error(`${part} ${name}: can't find ${block}`);
        }

        return `${found.start - place.start}-${found.end - place.start}`;
      });
    }
  }

  return spans;
}

/** How many blocks of code these reports miss. A function that didn't run is one. */
export function blocksIn(reports: Pick<EffectReport, 'not_run' | 'missed'>[]): number {
  return reports
    .map(e => (e.not_run?.length ?? 0) + Object.values(e.missed ?? {}).flat().length)
    .reduce((a, b) => a + b, 0);
}

/** An object's entries, one on each line. */
const lines = (entries: Record<string, unknown>) =>
  Object.entries(entries)
    .map(([name, entry]) => `  ${JSON.stringify(name)}: ${JSON.stringify(entry)}`)
    .join(',\n');

/**
 * The text of a JSON file with a report's effects, engine and outcomes after the fields in
 * `head`. Each item of a list in `head` has a line of its own, as do each effect, each
 * question and each block of the battle engine's code, so that changes can be read.
 */
export function reportText(
  head: Record<string, unknown>,
  effects: Record<string, unknown>,
  { engine, outcomes }: Pick<ScenarioReport, 'engine' | 'outcomes'>,
): string {
  // A list, such as of scenarios, has a line for each item.
  const fields = Object.entries(head).map(
    ([name, value]) =>
      `${JSON.stringify(name)}: ${JSON.stringify(value, null, Array.isArray(value) ? 1 : 0)},\n`,
  );
  return (
    `{\n${fields.join('')}"effects": {\n${lines(effects)}\n},\n` +
    `"engine": ${JSON.stringify(engine, null, 1)},\n"outcomes": {\n${lines(outcomes)}\n}\n}\n`
  );
}
