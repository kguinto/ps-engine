// Plays a scenario's choices with full teams, working out what they become.
//
// A legal team has six Pokémon, of which three or four are brought, so a copy of a scenario can
// have Pokémon on the bench that the scenario didn't. They come after its own in team preview, so
// every choice it made still means the same. If its team order named everyone it had, the added
// ones are named too; if it left some out, Showdown still brings them after the rest. The exception
// is when a Pokémon faints and the scenario had nobody left to replace it: Showdown now asks for a
// replacement. The first added Pokémon that can comes in, and uses its first move, a filler,
// whenever it's asked.
//
// What each side was asked is read from the scenario's recording, and compared with what it's
// asked now. A step that only asks for such a replacement is added to the choices.

import { Session } from './recorder.ts';
import type { Choices, Recording, Scenario, Step } from './scenario.ts';
import type { Battle, Request, Showdown } from './showdown.ts';
import { UnplayableChoices } from './unplayable-choices.ts';

const SIDES = ['p1', 'p2'] as const;

/** What a side is asked for. */
type Asked = 'nothing' | 'team' | 'replacement' | 'action';

function asked(request: Request | null): Asked {
  if (!request || request.wait) {
    return 'nothing';
  }

  if (request.teamPreview) {
    return 'team';
  }

  return request.forceSwitch ? 'replacement' : 'action';
}

const hasFainted = (request: Request, slot: number) =>
  request.side.pokemon[slot]?.condition.endsWith(' fnt') ?? true;

/** A choice for team preview that named the whole team, naming everyone who's brought now. */
function extendTeam(choice: string, original: number, { maxChosenTeamSize = 0 }: Request): string {
  const order = /^team (\d+)$/.exec(choice)?.[1] ?? '';

  if (order.length !== original) {
    return choice;
  }

  const added = Array.from({ length: maxChosenTeamSize }, (_, i) => i + 1).slice(original);
  return `team ${order}${added.join('')}`;
}

/** What each place on the field chooses, as Showdown reads a choice that leaves out the
 * places nobody can act from. */
function byPlace(choice: string, before: Request): string[] {
  const parts = choice.split(', ');
  const places = before.active?.length ?? before.forceSwitch?.length ?? parts.length;

  if (parts.length === places) {
    return parts;
  }

  const acts = (place: number) =>
    before.forceSwitch ? before.forceSwitch[place] === true : !hasFainted(before, place);
  return Array.from({ length: places }, (_, place) =>
    acts(place) ? (parts.shift() ?? 'pass') : 'pass',
  );
}

/** Whether the Pokémon at a place in the request was added to fill the team. */
type IsAdded = (request: Request, place: number) => boolean;

/** The scenario's choice, or `pass` everywhere, with the added Pokémon's own choices. */
function withAdded(
  choice: string | undefined,
  before: Request | null,
  now: Request,
  isAdded: IsAdded,
): string {
  const places = now.active?.length ?? now.forceSwitch?.length ?? 0;
  const parts =
    choice !== undefined && before
      ? byPlace(choice, before)
      : Array.from({ length: places }, () => 'pass');
  const bench = now.side.pokemon
    .map((_, place) => place)
    .filter(place => place >= places && isAdded(now, place) && !hasFainted(now, place));
  let changed = choice === undefined;

  for (let place = 0; place < places; place += 1) {
    // One that's reviving somebody isn't being replaced, and passes if the scenario did.
    const replaced =
      now.forceSwitch?.[place] === true &&
      parts[place] === 'pass' &&
      !now.side.pokemon[place]?.reviving;
    const next = replaced ? bench.shift() : undefined;

    if (next !== undefined) {
      parts[place] = `switch ${next + 1}`;
      changed = true;
    } else if (now.active && isAdded(now, place) && !hasFainted(now, place)) {
      parts[place] = 'move 1';
      changed = true;
    }
  }

  return changed ? parts.join(', ') : (choice as string);
}

/** A battle played with full teams. */
export interface FullTeamBattle {
  /** The choices that play it. */
  choices: Choices[];
  /** Its steps, together where they're one step of the scenario's. */
  steps: Step[][];
  winner: string | null;
}

/**
 * Plays a scenario whose teams have been filled.
 *
 * @param before - the recording of the scenario as it was
 * @param original - how many Pokémon each side had then
 * @param watch - called before the battle starts, as in the recorder's `Session`
 */
export function playWithFullTeams(
  showdown: Showdown,
  scenario: Scenario,
  before: Recording,
  original: [number, number],
  watch?: (battle: Battle) => void,
): FullTeamBattle {
  const session = new Session(showdown, scenario, undefined, watch);
  const choices: Choices[] = [];
  const steps: Step[][] = [[session.take({})]];
  // At team preview, they're in the order the teams were entered.
  const teams = SIDES.map(side => session.request(side)?.side.pokemon.map(p => p.ident) ?? []);
  const isAdded =
    (side: 0 | 1): IsAdded =>
    (request, place) =>
      (teams[side] ?? []).indexOf(request.side.pokemon[place]?.ident ?? '') >= original[side];

  const make = (step: Choices, own: boolean) => {
    session.choose(step);
    choices.push(step);
    const taken = session.take(step);

    if (own) {
      steps.push([taken]);
    } else {
      steps.at(-1)?.push(taken);
    }
  };

  /** Brings in replacements that the scenario wasn't asked for. */
  const replace = (index: number) => {
    const requests = before.steps[index]?.requests;

    for (;;) {
      const now = SIDES.map(side => session.request(side));
      const then = SIDES.map(side => asked((requests?.[side] ?? null) as Request | null));
      const extra = now.some((r, i) => asked(r) === 'replacement' && then[i] !== 'replacement');

      if (session.battle.ended || !extra || then.includes('replacement')) {
        return;
      }

      const step: Choices = {};

      for (const [i, side] of SIDES.entries()) {
        const request = now[i];

        if (request && asked(request) === 'replacement') {
          step[side] = withAdded(undefined, null, request, isAdded(i as 0 | 1));
        }
      }

      make(step, false);
    }
  };

  for (const [index, own] of scenario.choices.entries()) {
    replace(index);
    const step: Choices = { ...own };

    for (const [i, side] of SIDES.entries()) {
      const now = session.battle.ended ? null : session.request(side);
      const then = (before.steps[index]?.requests[side] ?? null) as Request | null;

      if (!now || asked(now) === 'nothing') {
        if (own[side] !== undefined) {
          throw new UnplayableChoices(`${side} isn't asked for "${own[side]}"`);
        }
      } else if (asked(now) === 'team') {
        step[side] = extendTeam(own[side] as string, original[i] as number, now);
      } else if (own[side] !== undefined && asked(now) !== asked(then)) {
        throw new UnplayableChoices(`${side} is asked for a ${asked(now)}`);
      } else {
        step[side] = withAdded(own[side], then, now, isAdded(i as 0 | 1));
      }
    }

    make(step, true);
  }

  // So that the last step gets as far as the scenario's did.
  replace(scenario.choices.length);

  return { choices, steps, winner: session.winner };
}
