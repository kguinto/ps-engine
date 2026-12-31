// Reduces a battle to what happened in it, leaving out who the Pokémon are, so that a scenario
// can be compared with a copy of itself that has other teams. team-trial.ts accepts a copy only if
// the two outlines are the same.
//
// The outline is Showdown's log, in order, with a Pokémon written as its position alone, HP as
// full, part or fainted, and a filler move that was replaced as `FILLER`, without the stat it
// raised. An ability in place of another counts as a filler too, in a line about the Pokémon that
// has it or that names it as its `[of]`, as Skill Swap's does. Every other line has to be there,
// in the same place: each move, miss, critical hit, super-effective hit, block, status and end of
// an effect. So the order Pokémon move in is compared too.
//
// The log doesn't show everything, so the outline of each step also has part of its state: the
// field, each side's conditions, and each Pokémon's position, status, item, whether it has
// fainted, and which volatile conditions it has.
//
// What's left out: team preview, since the teams differ; lines about Pokémon the copy added to
// fill a team, which only come in when a Pokémon faints with nobody left; and how much damage a
// hit did. The scenario's own `expect` can still ask for that.

import type { PokemonSnapshot, Snapshot, Step } from './scenario.ts';

/** One team in one version of the battle. */
export interface CastSide {
  /** Each Pokémon's name in the log, in the order the team was entered. */
  names: string[];
  /** How many of them the scenario had: the rest are there to fill the team. */
  original: number;
  /** For each Pokémon, the names of its moves that count as fillers, and of its ability if that
   * does. */
  fillers: string[][];
}

/** Both teams in one version of the battle. */
export type Cast = [CastSide, CastSide];

/** A Pokémon in a log line: its side, its position if it's in one, and its name. */
const IDENT = /(p[12])([ab]?): ([^|\n]*)/g;

/** Lines about setting up the battle, which name both teams. */
const SETUP =
  /^\|(?:gametype|player|gen|tier|rule|clearpoke|poke|teampreview|teamsize|start|t:|)(?:\||$)/;

/** What a filler does, in the lines straight after it. Something else's doing says what it's from. */
const RAISED = /^\|-(?:boost|unboost|setboost|fail|heal|singleturn)\|(?!.*\[from\])/;

/** The log lines each player sees of its own Pokémon, without the copies everyone else sees. */
function ownLines(log: string[]): string[] {
  const lines: string[] = [];

  for (let i = 0; i < log.length; i += 1) {
    if (log[i]?.startsWith('|split|')) {
      lines.push(log[i + 1] as string);
      i += 2;
    } else {
      lines.push(log[i] as string);
    }
  }

  return lines;
}

/** A line with only who did what, and whether it's a filler being used. */
function outlineLine(line: string, fillers: Set<string>): { text: string; fills: boolean } {
  const fields = line
    .replace(IDENT, '$1$2')
    .replace(/\|\[spread\][^|]*/, '|[spread]')
    .replace(/\b(\d+)\/(\d+)\b/g, (_, hp, most) => (hp === most ? 'full' : 'part'))
    .split('|')
    .map(field => (fillers.has(field) ? 'FILLER' : field));
  const fills = fields[1] === 'move' && fields[3] === 'FILLER';

  if (/^\|(?:switch|drag)\|/.test(line)) {
    fields.splice(3, 1);
  }

  if (fills) {
    // Whether it had anyone to aim at depends on whether it worked.
    fields.length = 4;
  }

  return { text: fields.join('|'), fills };
}

/** The log's part of the outline. */
function outlineLog(log: string[], cast: Cast): string[] {
  const kept: string[] = [];
  let filling: string | null = null;

  for (const line of ownLines(log).filter(l => !SETUP.test(l))) {
    const [, side = '', place = '', name = ''] = /(p[12])([ab]?): ([^|\n]*)/.exec(line) ?? [];
    const own = side ? cast[side === 'p1' ? 0 : 1] : null;
    const position = `${side}${place}`;

    // What a filler does goes with it.
    if (filling !== position || !RAISED.test(line)) {
      filling = null;

      if (!own || own.names.indexOf(name) < own.original) {
        // Two Pokémon of one name can't be told apart, so the fillers of both count.
        const fillers = own?.fillers.filter((_, i) => own.names[i] === name).flat() ?? [];
        // A line can name what another had, as Skill Swap's names the ability of its `[of]`.
        const [, ofSide = '', ofName = ''] = /\|\[of\] (p[12])[ab]?: ([^|\n]*)/.exec(line) ?? [];
        const of = ofSide ? cast[ofSide === 'p1' ? 0 : 1] : null;
        fillers.push(...(of?.fillers.filter((_, i) => of.names[i] === ofName).flat() ?? []));
        const { text, fills } = outlineLine(line, new Set(fillers));
        kept.push(text);
        filling = fills ? position : null;
      }
    }
  }

  return kept;
}

/** One Pokémon's part of the outline. */
const outlinePokemon = (p: PokemonSnapshot | null) =>
  p && {
    position: p.position,
    fainted: p.hp === 0,
    status: p.status,
    item: p.item,
    volatiles: Object.keys(p.volatiles),
  };

/** The state's part of the outline. */
function outlineState(state: Snapshot, cast: Cast): string[] {
  const { weather, terrain, field, sides } = state;
  return [
    `state ${JSON.stringify({ weather, terrain, field })}`,
    ...sides.map(
      ({ conditions, slots, pokemon }, i) =>
        `state p${i + 1} ${JSON.stringify({
          conditions,
          slots,
          pokemon: pokemon.slice(0, cast[i]?.original).map(outlinePokemon),
        })}`,
    ),
  ];
}

/**
 * The outline of some steps that are one step of the scenario: the step itself, and any
 * replacement that only a fuller team is asked for.
 */
export function outline(steps: Step[], cast: Cast): string[] {
  const last = steps.at(-1);
  return [
    ...outlineLog(
      steps.flatMap(step => step.log),
      cast,
    ),
    // Only how a refusal was meant and the request afterwards matter, and the request names
    // the team, so only the kind is kept.
    ...steps.flatMap(step => (step.refused ?? []).map(r => `refused ${r.side} ${r.kind}`)),
    ...(last ? outlineState(last.state, cast) : []),
  ];
}

/** How many lines are only in one of two outlines, and the first place they differ. */
export function compareOutlines(a: string[], b: string[]): { apart: number; first: string | null } {
  const at = a.findIndex((line, i) => line !== b[i]);

  if (at < 0 && a.length === b.length) {
    return { apart: 0, first: null };
  }

  const left = new Map<string, number>();

  for (const line of a) {
    left.set(line, (left.get(line) ?? 0) + 1);
  }

  let shared = 0;

  for (const line of b) {
    const count = left.get(line) ?? 0;

    if (count > 0) {
      left.set(line, count - 1);
      shared += 1;
    }
  }

  const place = at < 0 ? a.length : at;
  return {
    // The same lines in another order still differ.
    apart: Math.max(a.length + b.length - 2 * shared, 1),
    first: `${a[place] ?? 'the end'} became ${b[place] ?? 'the end'}`,
  };
}
