// Counts the outcomes of rolls that `outcomes.ts` sees, and turns them into the `outcomes` that
// `parity/exercised.json` has: for each question, the answers seen in a scenario, and those
// possible but never seen.
//
// What's possible is gathered from every battle, random ones included, since it doesn't depend
// on who played. What's seen is from scenarios only, as for code, apart from the damage roll:
// the random battles draw thousands of those, so they should give all 16 values by themselves,
// and one that doesn't come up means they aren't being sampled.
//
// A question with more than `MOST_FOR_EVERY` possible answers, such as which move Sleep Talk
// calls, would never be complete, so two different answers are enough for it. The damage roll is
// the exception: it needs all 16.
//
// The same can be had from only the scenarios the engine matches, for `parity/verified.json`.
// Random battles never count towards what's verified, not even for the damage roll, which
// still needs all 16 values there.

import type { ExcludedOutcome } from './exclusions.ts';
import { outcomeKey } from './exclusions.ts';
import { ENGINE } from './outcomes.ts';
import type { Answer, Outcome } from './outcomes.ts';

/**
 * One question's answers: those that were possible, and those seen in a scenario the engine
 * matches, in any scenario or in any battle.
 */
export interface Tally {
  possible: Set<Answer>;
  matching: Set<Answer>;
  scenarios: Set<Answer>;
  any: Set<Answer>;
}

/** Every effect's questions, each with its answers. */
export type Tallies = Map<string, Map<string, Tally>>;

/** How one question did. `missing` is left out when nothing is. */
export interface QuestionOutcomes {
  seen: Answer[];
  missing?: Answer[];
  /** `two` when two different answers are enough; left out when every answer is needed. */
  rule?: 'two';
}

/** One effect's questions, by question. */
export type OutcomesReport = Record<string, QuestionOutcomes>;

/** With more possible answers than this, two different ones are enough. */
export const MOST_FOR_EVERY = 8;

/** The question whose answers count from random battles too. */
const FROM_EVERY_BATTLE = { effect: ENGINE, question: 'damage' };

function tallyFor(tallies: Tallies, effect: string, question: string): Tally {
  const questions = tallies.get(effect) ?? new Map<string, Tally>();
  tallies.set(effect, questions);
  const tally = questions.get(question) ?? {
    possible: new Set(),
    matching: new Set(),
    scenarios: new Set(),
    any: new Set(),
  };
  questions.set(question, tally);
  return tally;
}

/**
 * Adds one outcome.
 *
 * @param matches - whether it's from a scenario the engine matches
 */
export function addOutcome(
  tallies: Tallies,
  outcome: Outcome,
  inScenario: boolean,
  matches = false,
) {
  const tally = tallyFor(tallies, outcome.effect, outcome.question);

  for (const answer of outcome.possible) {
    tally.possible.add(answer);
  }

  tally.any.add(outcome.answer);

  if (inScenario) {
    tally.scenarios.add(outcome.answer);
  }

  if (inScenario && matches) {
    tally.matching.add(outcome.answer);
  }
}

/** Adds what another set of battles saw. */
export function addTallies(to: Tallies, more: Tallies) {
  for (const [effect, questions] of more) {
    for (const [question, { possible, matching, scenarios, any }] of questions) {
      const tally = tallyFor(to, effect, question);
      possible.forEach(a => tally.possible.add(a));
      matching.forEach(a => tally.matching.add(a));
      scenarios.forEach(a => tally.scenarios.add(a));
      any.forEach(a => tally.any.add(a));
    }
  }
}

/** Answers in order: false before true, numbers by size, ids alphabetically. */
const sorted = (answers: Iterable<Answer>) =>
  [...answers].toSorted((a, b) => {
    if (typeof a === 'number' && typeof b === 'number') {
      return a - b;
    }

    return String(a) < String(b) ? -1 : Number(String(a) > String(b));
  });

/** Which battles' answers count as seen. */
export type SeenIn = 'scenarios' | 'matching';

/** One question's report. */
function reportQuestion(
  effect: string,
  question: string,
  tally: Tally,
  excluded: Set<string>,
  seenIn: SeenIn,
): QuestionOutcomes {
  const damage = effect === FROM_EVERY_BATTLE.effect && question === FROM_EVERY_BATTLE.question;
  const fromEvery = damage && seenIn === 'scenarios';
  const seen = fromEvery ? tally.any : tally[seenIn];
  const possible = [...tally.possible].filter(
    answer => !excluded.has(outcomeKey({ effect, question, answer })),
  );
  const two = !damage && possible.length > MOST_FOR_EVERY;
  const missing = two && seen.size >= 2 ? [] : possible.filter(a => !seen.has(a));
  return {
    seen: sorted(seen),
    ...(missing.length > 0 && { missing: sorted(missing) }),
    ...(two && { rule: 'two' as const }),
  };
}

/**
 * Each effect's outcomes, by effect and then question, without the answers that are excluded.
 *
 * @param seenIn - `matching` to count only the answers in scenarios the engine matches
 */
export function reportOutcomes(
  tallies: Tallies,
  excludedOutcomes: ExcludedOutcome[] = [],
  seenIn: SeenIn = 'scenarios',
): Map<string, OutcomesReport> {
  const excluded = new Set(excludedOutcomes.map(outcomeKey));
  return new Map(
    [...tallies].map(([effect, questions]) => [
      effect,
      Object.fromEntries(
        [...questions.keys()]
          .toSorted()
          .map(question => [
            question,
            reportQuestion(effect, question, questions.get(question) as Tally, excluded, seenIn),
          ]),
      ),
    ]),
  );
}

/** How many answers are possible, seen and missing over all the reports. */
export function countOutcomes(reports: Iterable<OutcomesReport>) {
  let seen = 0;
  let missing = 0;

  for (const report of reports) {
    for (const question of Object.values(report)) {
      seen += question.seen.length;
      missing += question.missing?.length ?? 0;
    }
  }

  return { seen, missing };
}
