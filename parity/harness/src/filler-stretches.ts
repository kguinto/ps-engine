// Splits what a battle runs into stretches by the move being used, for kept-code.ts, so that the
// battle engine's code that a scenario only ran while one of its fillers was used can be told
// from the rest. It's named for the fillers it serves; move-uses.ts, which follows each use for
// the names of rolls, is unrelated.
//
// A rewrite replaces a filler that the Pokémon can't learn, such as Nasty Plot, with one it can.
// kept-code.ts already excuses the replaced move's own code. But the filler also ran the battle
// engine's code for what it did: raising its user's stats, or failing once they were at +6. A
// quieter filler, such as Sleep Talk on a Pokémon that's awake, runs none of that, so without
// this the code check would only take a filler that does the same, such as Amnesia, which can
// change the Special Defense that a compared hit is measured against.
//
// So this asks a BlockCounter what has run at each start and end of a move's use, and marks each
// stretch with the move and the place of its user, or with nothing between moves. A move used
// inside another, as Sleep Talk calls one, has its own stretches. A block is excused only if
// every stretch that ran it was the use of a replaced filler: one that also ran anywhere else, or
// in any other move's use, is still required.

import type { Ran } from './code-blocks.ts';
import { FILLER_MOVES } from './fillers.ts';
import { wrapCall } from './method-wrap.ts';
import type { Scenario } from './scenario.ts';
import type { Battle, Pokemon } from './showdown.ts';

/** What ran during one stretch of a battle. */
export interface Stretch {
  /** The move being used, as `<side> <member> <move>` for its user's place in the team as it
   * was entered, or null between moves and for the Pokémon that only fill a team. */
  use: string | null;
  ran: Ran;
}

/**
 * Watches a battle that's about to start.
 *
 * @param members - how many of each side's Pokémon to watch: those that the scenario had
 * @param ranSoFar - what has run since it was last asked
 * @returns the stretches, added to as the battle goes on. Ask `ranSoFar` once more after the
 * battle, for the last of them, with {@link finishStretches}
 */
export function watchStretches(
  battle: Battle,
  members: readonly number[],
  ranSoFar: () => Ran,
): Stretch[] {
  const stretches: Stretch[] = [];
  const places = new Map<unknown, string>(
    battle.sides.flatMap(({ pokemon }, side) =>
      pokemon.slice(0, members[side]).map((p, member) => [p, `${side} ${member}`] as const),
    ),
  );
  const using: (string | null)[] = [];
  const cut = () => stretches.push({ use: using.at(-1) ?? null, ran: ranSoFar() });

  wrapCall(battle.actions, 'useMove', (use, move: string | { id: string }, user: Pokemon) => {
    cut();
    const place = places.get(user);
    using.push(
      place === undefined ? null : `${place} ${typeof move === 'string' ? move : move.id}`,
    );

    try {
      return use();
    } finally {
      cut();
      using.pop();
    }
  });
  return stretches;
}

/** Adds the stretch from the last move's end to the end of the battle. */
export function finishStretches(stretches: Stretch[], ranSoFar: () => Ran) {
  stretches.push({ use: null, ran: ranSoFar() });
}

/**
 * The fillers a rewrite replaced, by the place of the Pokémon that had them, as {@link Stretch}
 * names their uses. A move the scenario is about is never one, even where it's in the filler list.
 */
export function replacedFillers(before: Scenario, after: Scenario): Set<string> {
  const subjects = new Set(before.subjects);
  return new Set(
    before.players.flatMap(({ team }, side) =>
      team.flatMap(({ moves }, member) => {
        const now = after.players[side]?.team[member]?.moves ?? [];
        return moves
          .filter(move => FILLER_MOVES.includes(move) && !now.includes(move))
          .filter(move => !subjects.has(`move:${move}`))
          .map(move => `${side} ${member} ${move}`);
      }),
    ),
  );
}

/** Whether every stretch that ran any of this stretch of code was the use of one of `uses`. */
export function onlyDuring(
  stretches: readonly Stretch[],
  uses: ReadonlySet<string>,
  { file, start, end }: { file: string; start: number; end: number },
): boolean {
  const running = stretches.filter(({ ran }) => ran.get(file)?.subarray(start, end).includes(1));
  return running.length > 0 && running.every(({ use }) => use !== null && uses.has(use));
}
