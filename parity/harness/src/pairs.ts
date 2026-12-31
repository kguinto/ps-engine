// Counts which pairs of effects Showdown asks about the same event at the same moment, over
// every recorded battle, to help choose which interactions to test (#64). `cargo xtask parity
// pairs` runs it.
//
// Each time Showdown runs an event, it finds the handlers of every effect in play that has one,
// and runs them in turn. Effects whose handlers are found together are a pair. That's a guide,
// not a measure of what interacts: Limber and Lum Berry are both asked about a status, and
// neither changes what the other does. A handler that's only a fixed value, such as Battle
// Armor's, counts too.
//
// Scenarios and random battles are counted apart, since a pair that only random battles have
// is one that no scenario tests. Only battles on the newest Showdown are played.
//
// It writes the pairs as JSON, most battles first, and prints a summary.
//
// usage: node parity/harness/src/pairs.ts <versions> <parity folder> <random folder> <output>

import { globSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { newestBuild, readBuilds } from './builds.ts';
import { effectNamer } from './effect-calls.ts';
import { wrapMethod } from './method-wrap.ts';
import { replay } from './playback.ts';
import type { Recording, Scenario } from './scenario.ts';
import type { Battle, Effect } from './showdown.ts';
import { loadShowdown } from './showdown.ts';

/** How often a pair of effects was asked about one event together. */
export interface Pair {
  /** The two effects, in order, such as `ability:limber` and `item:lumberry`. */
  effects: [string, string];
  /** The scenarios it happened in. */
  scenarios: string[];
  /** How many random battles it happened in. */
  random: number;
  /** The events, with how many times each. */
  events: Record<string, number>;
}

/** Effects that are rules of the format, not of a battle's Pokémon or moves. */
const RULE = /^(format|rule|ruleset):/;

/** Notes, for one battle, each pair of effects whose handlers Showdown finds together. */
export function watchPairs(battle: Battle, seen: (pair: [string, string], event: string) => void) {
  const nameOf = effectNamer(battle.dex as never);
  wrapMethod(battle, 'findEventHandlers', (find, args) => {
    const handlers = find(...args) as { callback?: unknown; effect: Effect }[];
    const names = [
      ...new Set(
        handlers
          .filter(({ callback }) => callback !== undefined)
          .map(({ callback, effect }) => nameOf(callback, effect))
          .filter(name => !RULE.test(name)),
      ),
    ].toSorted();

    for (const [i, first] of names.entries()) {
      for (const second of names.slice(i + 1)) {
        seen([first, second], args[1] as string);
      }
    }

    return handlers;
  });
}

/** Pairs, as they're found battle by battle. A pair counts once in each battle it's in. */
export class PairCount {
  readonly #pairs = new Map<string, Pair>();

  /**
   * Starts a battle: a scenario's name, or null for a random battle. Gives what to call for
   * each pair found in it.
   */
  battle(name: string | null): (effects: [string, string], event: string) => void {
    const inThis = new Set<string>();

    return (effects, event) => {
      const key = effects.join(' ');
      const pair = this.#pairs.get(key) ?? { effects, scenarios: [], random: 0, events: {} };
      pair.events[event] = (pair.events[event] ?? 0) + 1;
      this.#pairs.set(key, pair);

      if (!inThis.has(key)) {
        inThis.add(key);

        if (name === null) {
          pair.random += 1;
        } else {
          pair.scenarios.push(name);
        }
      }
    };
  }

  /** Every pair, in most battles first, then by name. */
  pairs(): Pair[] {
    return [...this.#pairs.values()]
      .map(pair => ({ ...pair, scenarios: pair.scenarios.toSorted() }))
      .toSorted(
        (a, b) =>
          b.scenarios.length + b.random - (a.scenarios.length + a.random) ||
          a.effects.join().localeCompare(b.effects.join()),
      );
  }
}

/** The event a pair came up on most, by name if two came up as often. */
export const commonestEvent = (events: Record<string, number>) =>
  Object.entries(events).toSorted(([a, x], [b, y]) => y - x || a.localeCompare(b))[0]?.[0];

const readJson = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'));

/** Every pair in the battles, most battles first. */
function count(dir: string, commit: string, parity: string, randomFolder: string): Pair[] {
  const showdown = loadShowdown(dir);
  const tally = new PairCount();
  const battles = [
    ...globSync('scenarios/**/*.json', { cwd: parity }).map(file => {
      const name = file.replace(/^scenarios.(.*)\.json$/, '$1').replaceAll('\\', '/');
      const scenario = readJson(join(parity, file)) as Scenario;
      const recording = readJson(join(parity, 'recordings', `${name}.json`)) as Recording;
      return { name, scenario, recording };
    }),
    ...globSync('*.json', { cwd: randomFolder }).map(file => ({
      name: null,
      ...(readJson(join(randomFolder, file)) as { scenario: Scenario; recording: Recording }),
    })),
  ].filter(({ recording }) => recording.showdown === commit);

  for (const { name, scenario, recording } of battles) {
    const seen = tally.battle(name);
    const difference = replay(showdown, scenario, recording, battle => watchPairs(battle, seen));

    if (difference) {
      throw new Error(`${name ?? 'a random battle'} doesn't play back as recorded: ${difference}`);
    }
  }

  return tally.pairs();
}

const [versionsJson, parity, randomFolder, output] = process.argv.slice(2);

if (import.meta.main) {
  if (!versionsJson || !parity || !randomFolder || !output) {
    throw new Error('usage: pairs.ts <versions> <parity folder> <random folder> <output>');
  }

  const { dir, commit } = newestBuild(readBuilds(versionsJson));
  const pairs = count(dir, commit, parity, randomFolder);
  writeFileSync(output, `${JSON.stringify(pairs, null, 1)}\n`);
  const tested = pairs.filter(pair => pair.scenarios.length > 0);
  console.log(
    `${pairs.length} pairs of effects are asked about one event together; ` +
      `${tested.length} of them in a scenario, ${pairs.length - tested.length} only in random battles`,
  );

  for (const { effects, scenarios, random, events } of pairs.slice(0, 15)) {
    const most = commonestEvent(events);
    console.log(
      `  ${effects.join(' + ')}: ${scenarios.length} scenarios, ${random} random, mostly ${most}`,
    );
  }

  console.log(`all of them: ${output}`);
}
