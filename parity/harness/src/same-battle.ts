// Says how a scenario's battle and a copy of it with other teams differ, for legal-search.ts.
//
// battle-outline.ts makes the outline of each. This works out who's who in both, and which moves
// one has in place of the other's fillers, so that the outlines can be the same. Then it
// compares them, who won, and, for a scenario about a tie, every tie and random target by the name
// the engine is given it by, with the order it came out in.

import { compareOutlines, outline } from './battle-outline.ts';
import type { CastSide } from './battle-outline.ts';
import type { FullTeamBattle } from './full-team-choices.ts';
import type { PokemonSet, Recording, Step } from './scenario.ts';

/** A move's or an ability's name in the log. */
export type NameOf = (kind: 'moves' | 'abilities', id: string) => string;

/** Who was in one of the battles. */
interface Teams {
  /** Each side's Pokémon that the scenario has, not those that only fill its team. */
  teams: PokemonSet[][];
  /** Everyone's name in the log, by side, in the order the teams were entered. */
  names: string[][];
}

/** Every tie and random target, with the moves that were replaced written as `FILLER`. */
const tiesIn = (steps: Step[], fillers: Set<string>) =>
  JSON.stringify(
    steps.map(({ named }) =>
      Object.entries(named).map(([name, value]) => [
        name
          .split(':')
          .map(part => (fillers.has(part.replace(/#\d+$/, '')) ? 'FILLER' : part))
          .join(':'),
        value,
      ]),
    ),
  );

/** One side in both battles, with the names of the fillers that one has in the other's place. */
function castSide(
  before: Teams,
  after: Teams,
  side: number,
  nameOf: NameOf,
): { was: CastSide; is: CastSide } {
  const names = before.names[side] ?? [];
  const own = before.teams[side] ?? [];
  const copies = after.teams[side] ?? [];
  // An ability in place of another counts as a filler too: only a line that names it, such as one
  // about losing it, has it.
  const changed = own.map(({ ability, moves }, i) => [
    ...moves.filter((move, k) => copies[i]?.moves[k] !== move).map(id => nameOf('moves', id)),
    ...(copies[i]?.ability === ability ? [] : [nameOf('abilities', ability)]),
  ]);
  // Pokémon of one name can't be told apart in the log, so what one changed counts for all.
  const fillers = own.map(
    (_, i) => new Set(changed.filter((_moves, j) => names[j] === names[i]).flat()),
  );
  return {
    was: { names, original: own.length, fillers: fillers.map(replaced => [...replaced]) },
    is: {
      names: after.names[side] ?? [],
      original: own.length,
      fillers: own.map(({ ability, moves }, i) => {
        const copy = copies[i] as PokemonSet;
        return [
          ...moves.flatMap((move, k) =>
            fillers[i]?.has(nameOf('moves', move))
              ? [nameOf('moves', copy.moves[k] as string)]
              : [],
          ),
          ...(fillers[i]?.has(nameOf('abilities', ability))
            ? [nameOf('abilities', copy.ability)]
            : []),
        ];
      }),
    },
  };
}

/** Every move that's in the place of another, on either side: what it was, and what it is. */
function replacedMoves(before: Teams, after: Teams): { old: string; now: string }[] {
  const copies = after.teams.flat();
  return before.teams.flat().flatMap(({ moves }, i) =>
    moves.flatMap((old, k) => {
      const now = copies[i]?.moves[k] as string;
      return now === old ? [] : [{ old, now }];
    }),
  );
}

/**
 * How far apart the two battles are, and the first thing that differs, if anything does.
 *
 * @param withTies - whether the ties have to be the same too
 */
export function compareBattles(
  before: Teams & { recording: Recording },
  after: Teams & { battle: FullTeamBattle },
  { nameOf, withTies }: { nameOf: NameOf; withTies: boolean },
): { apart: number; first: string | null } {
  const { recording } = before;
  const { battle } = after;
  const [red, blue] = [0, 1].map(side => castSide(before, after, side, nameOf)) as [
    ReturnType<typeof castSide>,
    ReturnType<typeof castSide>,
  ];
  const compared = compareOutlines(
    recording.steps.flatMap(step => outline([step], [red.was, blue.was])),
    battle.steps.flatMap(steps => outline(steps, [red.is, blue.is])),
  );

  if (compared.first !== null) {
    return compared;
  }

  if (recording.winner !== battle.winner) {
    return { apart: 1, first: `${recording.winner} wins became ${battle.winner}` };
  }

  if (withTies) {
    const replaced = replacedMoves(before, after);
    const then = tiesIn(recording.steps, new Set(replaced.map(({ old }) => old)));
    const still = tiesIn(battle.steps.flat(), new Set(replaced.map(({ now }) => now)));

    if (then !== still) {
      return { apart: 1, first: `the ties ${then} became ${still}` };
    }
  }

  return compared;
}
