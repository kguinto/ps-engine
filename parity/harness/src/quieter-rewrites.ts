// Looks for rewrites whose fillers and abilities change less of what the battle uses, once
// legal-search.ts has found some that play the scenario the same way.
//
// A filler or a new ability can change something the battle uses, such as the Special Defense
// that a hit is measured against (battle-uses.ts), without changing what the log shows. So for the
// QUIETED rewrites that change the least, this takes each Pokémon whose set changes something, and
// tries every other filler, ability and stand-in species it could have, its own species first. It
// stops for that Pokémon once a few change nothing because of it.
//
// A set that changes less often plays the battle a little differently, because it changes who
// wins a Speed tie or which way a roll goes with the scenario's seed. Another seed can settle
// that, so if none of the sets gave a rewrite in the Pokémon's own species, those that came
// within NEARLY of one are tried again with other seeds. NEARLY keeps that to sets one or two
// steps from playing the same, since seeds are dear: each is a whole battle, for each of the
// QUIETED rewrites and each Pokémon in them that changes something.
//
// Rewrites that change less come first. Those that change more are still given, since a scenario
// with an unsuitable filler and a note in the report is better than none.

import type { Variants } from './legal-variants.ts';
import type { PokemonSet, Scenario } from './scenario.ts';
import type { Tried } from './team-trial.ts';

// These two are this search's own. The limits it shares with legal-search.ts come in `Trials`.

/** How many rewrites, those that change the least, are tried with other fillers and abilities. */
const QUIETED = 2;

/** How far off a set can be with the rewrite's seed to be tried with others. */
const NEARLY = 2;

/** What the search for one scenario lends to this, so that both use the same limits. */
export interface Trials {
  /** Where the second side's sets start among both sides'. */
  readonly split: number;
  /** How many rewrites may differ only in what one Pokémon became: here, how many that change
   * nothing because of one Pokémon are enough. */
  readonly mostForOne: number;
  /** How many of the closest sets are tried with other seeds, and how many seeds. */
  readonly closest: number;
  readonly seeds: number;
  /** Plays the scenario with these sets and seed, unless that's been done. */
  play(sets: PokemonSet[], seed: string): Tried;
  /** The nth of the seeds tried after the scenario's own. */
  seedOf(n: number): string;
}

/** Rewrites that change less of what the battle uses first, otherwise in the same order. */
const byChanges = (tried: Tried[]) => tried.toSorted((a, b) => a.changes.length - b.changes.length);

/** Whose fillers and abilities change what a rewrite's battle uses, by their places among both
 * sides' sets. */
const loud = ({ changes }: Tried, split: number) =>
  new Set(changes.map(({ before: { side, member } }) => member + side * split));

/** The rewrites that change less with one of these sets for the Pokémon at `i`, up to a few that
 * change nothing because of it. */
function quietenOne(trials: Trials, start: Tried, i: number, sets: PokemonSet[]): Tried[] {
  const { species } = start.sets[i] as PokemonSet;
  const { seed } = start.rewrite as Scenario;
  const lessThanBefore = ({ changes }: Tried) => changes.length < start.changes.length;
  const found: Tried[] = [];
  const isEnough = () =>
    found.filter(tried => !loud(tried, trials.split).has(i)).length >= trials.mostForOne;
  const close: Tried[] = [];

  // The species it is comes first.
  for (const set of [
    ...sets.filter(other => other.species === species),
    ...sets.filter(other => other.species !== species),
  ]) {
    if (isEnough()) {
      break;
    }

    const tried = trials.play(start.sets.with(i, set), seed);

    if (lessThanBefore(tried)) {
      (tried.rewrite ? found : close).push(tried);
    }
  }

  // The species it is stays nearest to the scenario, so other seeds are worth trying for it even
  // if another species gave a rewrite.
  const isLikeStart = ({ sets: tried }: Tried) => tried[i]?.species === species;

  if (!found.some(isLikeStart)) {
    const before = found.length;
    const nearest = close
      .filter(tried => tried.apart <= NEARLY && (before === 0 || isLikeStart(tried)))
      .slice(0, trials.closest);

    for (const nearly of nearest) {
      for (let n = 1; n <= trials.seeds && found.length === before; n += 1) {
        const tried = trials.play(nearly.sets, trials.seedOf(n));

        if (tried.rewrite && lessThanBefore(tried)) {
          found.push(tried);
        }
      }
    }
  }

  return found;
}

/** Tries others for each Pokémon whose filler or ability changes what a rewrite's battle uses,
 * and gives the rewrites that change less. */
function quieten(trials: Trials, start: Tried, options: Variants[]): Tried[] {
  const quieter: Tried[] = [];
  let best = start;

  for (const i of loud(start, trials.split)) {
    const found = quietenOne(trials, best, i, options[i]?.every() ?? []);
    quieter.push(...found);
    best = byChanges([best, ...found])[0] as Tried;
  }

  return quieter;
}

/**
 * The rewrites found, with any that change less of what the battle uses, those that change least
 * first.
 *
 * @param first - the rewrites the search found, in the order it found them
 * @param options - what each Pokémon could become, by its place among both sides' sets
 */
export function quieterRewrites(first: Tried[], options: Variants[], trials: Trials): Tried[] {
  const quieter = byChanges(first)
    .slice(0, QUIETED)
    .flatMap(tried => quieten(trials, tried, options));
  return byChanges([...new Set([...first, ...quieter])]);
}
