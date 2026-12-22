// Plays a recording again on Showdown from its numbers, and finds where it first
// differs. That's how the harness checks itself: each step must come out identical,
// and every number must be used. Checking (record.ts and check.ts), coverage
// (measure.ts and pairs.ts) and tracing (trace.ts) all play recordings again here, so
// a check added here applies to all of them.
//
// It plays with the recorder's `Session` and `play`, the loop that records a scenario,
// so it makes the same checks on choices and the battle's end. Each step is compared
// as soon as it ends, so a difference names the first step that differs and play stops
// there. A different seed from the recording's is used, so that a number drawn from the
// wrong place can't go unnoticed: every number comes from the recording.

import { isDeepStrictEqual } from 'node:util';

import type { Names } from './names.ts';
import { play, Session } from './recorder.ts';
import type { Recording, Scenario, Step } from './scenario.ts';
import type { Battle, Showdown } from './showdown.ts';

/**
 * Plays a recording again from its numbers, and returns the first difference.
 *
 * @remarks
 * Each step is compared as soon as it ends, so the difference named is in the first step
 * that differs. Then come any numbers left unused, and the rest of the recording, such as
 * the winner. A battle that can't be played as the scenario says throws, as recording it
 * would.
 *
 * @param watch - called before the battle starts, as in the recorder's `Session`
 * @param stepEnds - called as each step ends, before the session takes it and forgets its
 * names
 */
export function replay(
  showdown: Showdown,
  scenario: Scenario,
  recording: Recording,
  watch?: (battle: Battle, names: Names) => void,
  stepEnds?: () => void,
): string | null {
  const numbers = recording.steps.flatMap(step => step.numbers);
  const tape = numbers[Symbol.iterator]();
  // A different seed, so that a number from the wrong place can't go unnoticed.
  const session = new Session(showdown, { ...scenario, seed: 'sodium,0' }, tape, watch);
  const steps: Step[] = [];
  const different = play(session, scenario, (choices, i) => {
    stepEnds?.();
    const step = session.take(choices);
    steps.push(step);
    return difference(recording.steps[i], step, `/steps/${i}`);
  });

  if (different) {
    return different;
  }

  if (!tape.next().done) {
    return 'not every recorded number was used';
  }

  const { showdown: commit, scenario: hash } = recording;
  const again = {
    showdown: commit,
    scenario: hash,
    setup: session.setup,
    steps,
    winner: session.winner,
  };
  return difference(recording, again);
}

/** Where two values first differ, as a path. */
export function difference(a: unknown, b: unknown, path = ''): string | null {
  if (isDeepStrictEqual(a, b)) {
    return null;
  }

  if (a && b && typeof a === 'object' && typeof b === 'object') {
    for (const key of new Set([...Object.keys(a), ...Object.keys(b)])) {
      const inner = difference(
        (a as Record<string, unknown>)[key],
        (b as Record<string, unknown>)[key],
        `${path}/${key}`,
      );

      if (inner) {
        return inner;
      }
    }

    return `${path}: the same parts in a different order`;
  }

  return `${path}: ${JSON.stringify(a)} became ${JSON.stringify(b)}`;
}
