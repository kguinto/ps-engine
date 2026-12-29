// Writes a scenario's `about` again for a copy of it with other teams, and says which copies need
// reading most.
//
// Only names change. If two Pokémon of one name became different ones, or one became another that
// the `about` names too, the text could mean either, so there's no `about` to write. Whether the
// rest of the sentence is still true isn't something a program can tell, so the copy's notes
// point at the two ways it's most likely not to be: a name in it changed, or it compares amounts,
// such as damage, that two of the same Pokémon showed and two different ones no longer do.

import type { Written } from './expected-text.ts';
import type { Scenario } from './scenario.ts';

/** A name as a whole word, with the article before it if there is one. */
const named = (name: string) =>
  new RegExp(String.raw`\b(an? )?${name.replace(/[^\w ]/g, String.raw`\$&`)}(?!\w)`, 'gi');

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
  const names = renamed(
    before.flat().map(p => p.name),
    before.flatMap((side, s) => side.map((_, i) => after[s]?.[i]?.name as string)),
  );
  let text = about;

  for (const [old, [now = old, ...others]] of names) {
    if (named(old).test(about) && (now !== old || others.length > 0)) {
      if (others.length > 0 || named(now).test(about)) {
        return null;
      }

      const [article, capital] = /^[aeiou]/i.test(now) ? ['an ', 'An '] : ['a ', 'A '];
      text = text.replace(named(old), (_, had: string = '') => {
        const has = had.startsWith('A') ? capital : article;
        return (had && has) + now;
      });
    }
  }

  return text;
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

  return notes;
}
