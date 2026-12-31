// What a rewrite written by hand (hand-rewrite.ts) has gone without, for kept-code.ts, which
// excuses the code of what's gone.
//
// A rewrite that make-legal finds keeps each Pokémon in its place, so kept-code.ts asks what
// each place lost: the move or ability that was there and isn't now. A rewrite written by hand
// can move a move from one Pokémon to another, or bring in a Pokémon in a place the scenario
// had another one, so asking by place would excuse the code of a move that's still there,
// only elsewhere. So these ask by presence: a move, ability or item is gone only if no Pokémon
// in the rewrite has it, and a filler counts as replaced only if no Pokémon has it. An effect
// that the scenario names as a subject is never gone.

import { FILLER_MOVES } from './fillers.ts';
import type { PokemonSet, Scenario } from './scenario.ts';

/** A Pokémon's moves, ability and item, such as `item:leftovers`. */
const effectsHeld = ({ ability, item, moves }: PokemonSet) => [
  `ability:${ability}`,
  ...(item === null ? [] : [`item:${item}`]),
  ...moves.map(move => `move:${move}`),
];

/** Every move, ability and item that a scenario's Pokémon have. */
const effectsOf = ({ players }: Scenario): Set<string> =>
  new Set(players.flatMap(({ team }) => team.flatMap(effectsHeld)));

/** The moves, abilities and items of the scenario that no Pokémon in the rewrite has, except
 * its subjects. */
export function absentEffects(before: Scenario, after: Scenario): Set<string> {
  const subjects = new Set(before.subjects);
  const now = effectsOf(after);
  return new Set([...effectsOf(before)].filter(e => !now.has(e) && !subjects.has(e)));
}

/**
 * The fillers of the scenario that no Pokémon in the rewrite has, by the place of each Pokémon
 * in the scenario that had one, as filler-stretches.ts names their uses. A subject is never one.
 */
export function absentFillers(before: Scenario, after: Scenario): Set<string> {
  const now = effectsOf(after);
  const subjects = new Set(before.subjects);
  return new Set(
    before.players.flatMap(({ team }, side) =>
      team.flatMap(({ moves }, member) =>
        moves
          .filter(move => FILLER_MOVES.includes(move) && !now.has(`move:${move}`))
          .filter(move => !subjects.has(`move:${move}`))
          .map(move => `${side} ${member} ${move}`),
      ),
    ),
  );
}
