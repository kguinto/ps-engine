// Writes the text a scenario expects again for a copy of it with other teams.
//
// Only what follows from a Pokémon being another one changes: its name after its position, its
// name and gender in the details of it switching in, its HP when that's written as full, and the
// name of a move it uses that was replaced, with what that move raises.
// Everything else stays, digit for digit, so text can't become easier to find. Two Pokémon of one
// name on a side may have become different ones, so each way of reading the name is tried. The copy
// expects every one that its log has, since the text may have been there for either, and there
// has to be one.

import type { Step } from './scenario.ts';
import type { Request } from './showdown.ts';

/** A Pokémon as the log writes it. */
export interface Written {
  name: string;
  /** Its details, such as `Snorlax, L50, M`. */
  details: string;
  maxhp: number;
  /** The names of its moves, in order. */
  moves: string[];
}

/** The most ways to read a text that are tried. */
const MOST_READINGS = 64;

/** One text with every way to read the names in it. */
function readings(text: string, before: Written[][], after: Written[][]): string[] {
  let all = [''];
  let from = 0;

  for (const match of text.matchAll(
    /(p([12])[ab]?: )([^|\n]*)((?:\|[^|\n]*, L50[^|\n]*)?)((?:\|(\d+)\/\6(?!\d))?)/g,
  )) {
    const [whole, position = '', side = '', name = '', details = '', hp = '', full = ''] = match;
    const team = Number(side) - 1;
    const kept = text.slice(from, match.index);
    // Text can stop partway through a name, such as `p2a: Snor`.
    const members = (before[team] ?? []).flatMap((p, i) =>
      p.name === name ? [[p, after[team]?.[i] as Written] as const] : [],
    );
    const [, used = ''] = /^\|([^|\n]*)/.exec(text.slice(match.index + whole.length)) ?? [];
    const uses = kept.endsWith('|move|') && used !== '';
    const ways = members.map(([old, now]) => {
      const newDetails = details === `|${old.details}` ? `|${now.details}` : details;
      const newHp = Number(full) === old.maxhp ? `|${now.maxhp}/${now.maxhp}` : hp;
      const slot = uses ? old.moves.indexOf(used) : -1;
      // Only a move that was replaced is in another's place.
      const move = slot < 0 ? used : (now.moves[slot] ?? used);
      return `${position}${now.name}${newDetails}${newHp}${uses ? `|${move}` : ''}`;
    });
    const next = ways.length > 0 ? [...new Set(ways)] : [whole];
    all = all.flatMap(start => next.map(way => start + kept + way)).slice(0, MOST_READINGS);
    from = match.index + whole.length + (uses && ways.length > 0 ? used.length + 1 : 0);
  }

  return all.map(start => start + text.slice(from));
}

/** What a filler does, in the lines straight after it, for the Pokémon that used it. */
const RAISES = String.raw`(?:\n\|-(?:boost|unboost|setboost|fail|heal|singleturn)\|\1[^\n]*)`;

/** The text with what each filler does as the copy's log has it, where the move was replaced. */
function withRaises(text: string, log: string, replaced: Set<string>): string {
  return text.replace(
    new RegExp(String.raw`\|move\|(p[12][ab]?: [^|\n]*)\|([^|\n]*)\|[^\n]*${RAISES}+`, 'g'),
    (whole, _user, move: string) => {
      if (!replaced.has(move)) {
        return whole;
      }

      const [used = ''] = whole.split('\n');
      const at = `\n${log}`.indexOf(`\n${used}\n`);
      const now = new RegExp(`^${RAISES.replace(String.raw`\1`, 'p[12]')}+`).exec(
        log.slice(at + used.length),
      );
      return at < 0 || !now ? whole : used + now[0];
    },
  );
}

/**
 * The texts the copy should expect, or the first one its log doesn't have, as an error.
 *
 * @param before - each side's Pokémon as they were, in team order
 * @param after - the same Pokémon in the copy
 */
export function expectedText(
  expect: string[],
  log: string,
  before: Written[][],
  after: Written[][],
): { texts: string[] } | { missing: string } {
  const texts: string[] = [];
  const replaced = new Set(
    after.flatMap((side, s) =>
      side.flatMap(({ moves }, i) => moves.filter((m, k) => before[s]?.[i]?.moves[k] !== m)),
    ),
  );

  for (const text of expect) {
    const found = readings(text, before, after)
      .map(reading => withRaises(reading, log, replaced))
      .filter(reading => log.includes(reading));

    if (found.length === 0) {
      return { missing: text };
    }

    texts.push(...new Set(found));
  }

  return { texts };
}

/** The Pokémon of both teams, from what each side is asked at team preview. */
export const writtenAt = (
  { requests }: Pick<Step, 'requests'>,
  moveName: (id: string) => string,
): Written[][] =>
  [requests.p1, requests.p2].map(request =>
    (request as Request).side.pokemon.map(({ ident, details, condition, moves }) => ({
      name: ident.slice('p1: '.length),
      details,
      maxhp: Number(condition.split('/')[1]),
      moves: moves.map(id => moveName(id)),
    })),
  );
