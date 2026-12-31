// Writes a scenario's `expect` and `about` again for a copy of it with other teams, and says
// which copies need reading most.
//
// In `expect`, only what follows from a Pokémon being another one changes: its name after its
// position, its name and gender in the details of it switching in, its HP when that's written as
// full, the name of a move it uses that was replaced, with what that move raises, and the name of
// an ability it has in place of another, where a line such as Skill Swap's or Worry Seed's shows
// the one it had before. legal-variants.ts keeps every ability that `expect` names except Honey
// Gather, which nobody can have, so today that's only ever Honey Gather's replacement. Everything
// else stays, digit for digit, so text can't become easier to find. Two Pokémon of one name on a
// side may have become different ones, so each way of reading the name is tried. The copy expects
// every one that its log has, since the text may have been there for either, and there has to be
// one.
//
// In `about`, only names change. If two Pokémon of one name became different ones, or any became
// one that the `about` names already, the text could mean either, so there's no `about` to write.
// That goes for a Pokémon the `about` doesn't name too: "when Dondozo is knocked out" is no longer
// clear once the Snorlax facing it is another Dondozo. team-trial.ts keeps the same names off the
// bench. The same goes for the names it gets, so a Garchomp can't become an Emolga once the Snorlax
// that the `about` names has. Whether the rest of the sentence is still true isn't something a
// program can tell, so the copy's notes point at two ways it's likely not to be: a name in it
// changed, or it compares amounts, such as damage, that two of the same Pokémon showed and two
// different ones no longer do. battle-uses.ts finds a third: a filler or ability that changes
// something the battle uses. And where the copy has another seed, an amount that `expect` pins,
// such as HP after a hit, is still there digit for digit, but may now come from another roll or
// another attacker that happened to give the same number. Last, a Pokémon that had more Stat
// Points than a set may have now has fewer, which can change what a hit does to it or by it.

import { MOST_POINTS, othersThanSpeed } from './legal-variants.ts';
import type { Scenario, Stats, Step } from './scenario.ts';
import type { Request } from './showdown.ts';

/** A Pokémon as the log writes it. */
export interface Written {
  name: string;
  /** Its species without a forme, which is also its name unless it has a nickname. */
  species: string;
  /** Its details, such as `Snorlax, L50, M`. */
  details: string;
  maxhp: number;
  /** The names of its moves, in order. */
  moves: string[];
  /** The name of the ability it starts with. */
  ability: string;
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

/**
 * One text with every way to write the abilities that were replaced in it, as a whole field of a
 * line. A line doesn't always write the ability next to its Pokémon, so where several had the same
 * one, each of their new abilities is tried.
 */
function abilityReadings(text: string, before: Written[][], after: Written[][]): string[] {
  const now = new Map<string, Set<string>>();
  before.forEach((side, s) => {
    side.forEach(({ ability }, i) => {
      const copy = after[s]?.[i]?.ability;

      if (copy !== undefined && copy !== ability) {
        now.set(ability, (now.get(ability) ?? new Set()).add(copy));
      }
    });
  });
  let all = [''];
  let from = 0;

  for (const match of text.matchAll(/(?<=\||ability: )(?!ability: )[^|\n]+(?=\||\n|$)/g)) {
    const ways = now.get(match[0]);

    if (ways) {
      const kept = text.slice(from, match.index);
      all = all.flatMap(start => [...ways].map(way => start + kept + way)).slice(0, MOST_READINGS);
      from = match.index + match[0].length;
    }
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
      .flatMap(reading => abilityReadings(reading, before, after))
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
  baseSpecies: (species: string) => string,
  abilityName: (id: string) => string,
): Written[][] =>
  [requests.p1, requests.p2].map(request =>
    (request as Request).side.pokemon.map(({ ident, details, condition, moves, baseAbility }) => ({
      name: ident.slice('p1: '.length),
      species: baseSpecies(details.split(',')[0] as string),
      details,
      maxhp: Number(condition.split('/')[1]),
      moves: moves.map(id => moveName(id)),
      ability: abilityName(baseAbility),
    })),
  );

/**
 * A name as a whole word, with the article before it if there is one, and the `s` of several. Words
 * may come around it, as in `Mega Gengar's` or `Palafin-Hero`, but it isn't in `Gengarite`.
 */
const named = (name: string) => {
  const letters = name.replace(/[^\w ’]/g, String.raw`\$&`).replaceAll('’', "['’]");
  return new RegExp(String.raw`\b(an? )?${letters}(s?)(?!\w)`, 'gi');
};

/** Whether an `about` names a species, given without its forme, in any forme. */
export const namesSpecies = (about: string, species: string): boolean => named(species).test(about);

/** Whether a line of `expect` pins HP short of full, such as `|-damage|p2a: Snorlax|166/235`. */
const pinsHp = (text: string) =>
  [...text.matchAll(/\|(\d+)\/(\d+)/g)].some(([, hp, max]) => hp !== max);

/** Words that compare amounts. */
const COMPARES =
  /\b(?:times|twice|half|halves|halved|more|less|double[ds]?|third|quarter|stronger|weaker|strengthens|weakens|boosts|raises|damage)\b/i;

/** Each name on the left with what the Pokémon that had it are called on the right. */
function renamed(before: string[], after: string[]): Map<string, Set<string>> {
  const names = new Map<string, Set<string>>();
  before.forEach((name, i) => {
    names.set(name, (names.get(name) ?? new Set()).add(after[i] as string));
  });
  return names;
}

/** `about` with the names of the Pokémon that changed, or null if one could mean two. */
export function aboutText(about: string, before: Written[][], after: Written[][]): string | null {
  // By species, since an `about` can name one that the log only calls by its nickname.
  const was = before.flatMap(side => side.map(({ species }) => species));
  const is = before.flatMap((side, s) => side.map((_, i) => after[s]?.[i]?.species as string));

  if (is.some((now, i) => now !== was[i] && namesSpecies(about, now))) {
    return null;
  }

  let text = about;

  for (const [old, [now = old, ...others]] of renamed(was, is)) {
    if (namesSpecies(about, old) && (now !== old || others.length > 0)) {
      if (others.length > 0) {
        return null;
      }

      const [article, capital] = /^[aeiou]/i.test(now) ? ['an ', 'An '] : ['a ', 'A '];
      text = text.replace(named(old), (_, had: string = '', several: string = '') => {
        const has = had.startsWith('A') ? capital : article;
        return (had && has) + now + several;
      });
    }
  }

  // A name it has now can't be for Pokémon that were different ones.
  const shared = [...renamed(is, was)].some(
    ([now, origins]) => origins.size > 1 && namesSpecies(text, now),
  );
  return shared ? null : text;
}

/** What to look at when reading a rewrite against its scenario. */
export function readingNotes(before: Scenario, after: Scenario): string[] {
  const species = ({ players }: Scenario) =>
    players.map(({ team }, side) =>
      team.slice(0, before.players[side]?.team.length).map(set => set.species),
    );
  const split = [...renamed(species(before).flat(), species(after).flat())].filter(
    ([, now]) => now.size > 1,
  );
  const notes = before.about === after.about ? [] : [`it's now about: ${after.about}`];

  if (split.length > 0 && COMPARES.test(before.about)) {
    const pairs = split.map(([old, now]) => `${old} (now ${[...now].join(', ')})`);
    notes.push(`it may compare what happened to each ${pairs.join(' and each ')}`);
  }

  const lowered = before.players.flatMap(({ team }, side) =>
    team.flatMap((set, i) => {
      const now = after.players[side]?.team[i];

      if (!now || othersThanSpeed(set.stat_points) + set.stat_points.spe <= MOST_POINTS) {
        return [];
      }

      const changes = (Object.keys(set.stat_points) as (keyof Stats)[])
        .filter(stat => stat !== 'spe' && now.stat_points[stat] !== set.stat_points[stat])
        .map(stat => `${stat} ${set.stat_points[stat]} to ${now.stat_points[stat]}`);
      const who = now.species === set.species ? set.species : `${set.species} (now ${now.species})`;
      return [`${who}: ${changes.join(', ')}`];
    }),
  );

  if (lowered.length > 0) {
    notes.push(
      `it had more than ${MOST_POINTS} Stat Points, so what a hit does may differ: ${lowered.join('; ')}`,
    );
  }

  const pinned = after.expect.filter(pinsHp);

  if (after.seed !== before.seed && pinned.length > 0) {
    const lines = pinned.map(text => JSON.stringify(text)).join(', ');
    notes.push(
      `it has another seed, so HP that its expect pins may come from another roll: ${lines}`,
    );
  }

  return notes;
}
