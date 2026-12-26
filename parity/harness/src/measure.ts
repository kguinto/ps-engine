// Plays recordings again and measures which code of effects, and of the battle engine,
// runs in them. `coverage.ts` runs it in several threads, each with some of the battles, and
// puts the results together. It can also be called directly, but only once in a process,
// before Showdown is loaded: code loaded earlier can't be counted.
//
// Every battle has to come out exactly as recorded, so what's measured is what the
// recordings hold.
//
// It also watches each battle's rolls (outcomes.ts), and counts which ways they went.
//
// What ran in the scenarios the engine matches is kept apart too, for `verified.json`.

import { readFileSync } from 'node:fs';
import { isMainThread, parentPort, workerData } from 'node:worker_threads';

import { addRan, BlockCounter, hasRun } from './code-blocks.ts';
import type { Place, Ran } from './code-blocks.ts';
import { abilitiesItemsAndMoves, effectCallbacks } from './effects.ts';
import { effectsWithoutCode, handledElsewhere, watchUses } from './effects-without-code.ts';
import type { Callback } from './effects.ts';
import { engineCallbacks } from './engine-code.ts';
import { addOutcome } from './outcome-report.ts';
import type { Tallies } from './outcome-report.ts';
import { watchOutcomes } from './outcomes.ts';
import { replay } from './playback.ts';
import type { Recording, Scenario } from './scenario.ts';
import { loadShowdown } from './showdown.ts';

/**
 * A recorded battle: a scenario with its recording, and whether the engine matches it, or a
 * random battle's one file.
 */
export type Battle =
  { name: string; scenario: string; recording: string; matches: boolean } | { random: string };

/** What to measure. */
export interface Job {
  /** The folder of the Showdown build the battles were recorded on. */
  showdown: string;
  /** ps-data's `data` folder. */
  gameData: string;
  /** The regulation whose rules count, such as `M-D`. */
  regulation: string;
  battles: Battle[];
}

/** The battles an effect's code ran in: which scenarios, and how many random ones. */
export interface Uses {
  scenarios: string[];
  random: number;
}

/** A function that's measured, and where it is. */
export type Located = Omit<Callback, 'run'> & { place: Place };

/** What ran, over all of a job's battles. */
export interface Measured {
  generation: number;
  /** Every callback of every effect, whether or not it ran. */
  callbacks: Located[];
  /** Abilities, items and moves with no function of their own, such as `ability:levitate`. */
  withoutCode: string[];
  /** Those of `withoutCode` that do something in battle, such as `ability:levitate`. */
  handledElsewhere: string[];
  /** Every method of the battle engine, whether or not it ran. */
  engine: Located[];
  /** Only effects whose code ran. */
  uses: Map<string, Uses>;
  /** The code that ran in any battle. */
  ran: Ran;
  /** The code that ran in a scenario. */
  ranInScenarios: Ran;
  /** The code that ran in a scenario the engine matches. */
  ranInMatching: Ran;
  /** The rolls' outcomes, in scenarios and in any battle. */
  outcomes: Tallies;
}

const readJson = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'));

function load(battle: Battle): { scenario: Scenario; recording: Recording } {
  if ('random' in battle) {
    return readJson(battle.random) as { scenario: Scenario; recording: Recording };
  }

  return {
    scenario: readJson(battle.scenario) as Scenario,
    recording: readJson(battle.recording) as Recording,
  };
}

/** Plays each battle and measures what ran. */
export async function measure(job: Job): Promise<Measured> {
  const counter = await BlockCounter.start();
  const showdown = loadShowdown(job.showdown);
  const effects = effectCallbacks(showdown, job.gameData);
  const functions = [...effects, ...engineCallbacks(showdown, job.regulation)];
  // All at once: afterwards, the inspector only knows of functions that have run since.
  const places = await counter.locate(functions.map(f => f.run));
  const located = functions.map(({ effect, name }, i) => ({
    effect,
    name,
    place: places[i] as Place,
  }));
  const callbacks = located.slice(0, effects.length);
  const engine = located.slice(effects.length);
  const listed = abilitiesItemsAndMoves(job.gameData);
  const withoutCode = effectsWithoutCode(listed, effects);
  // Every move's data rolls count for it, whether or not it has functions of its own.
  const moves = new Set(listed.filter(effect => effect.startsWith('move:')));
  const uses: Measured['uses'] = new Map();
  const total: Ran = new Map();
  const inScenarios: Ran = new Map();
  const inMatching: Ran = new Map();
  const outcomes: Tallies = new Map();

  for (const battle of job.battles) {
    const { scenario, recording } = load(battle);
    const mattered = new Set<string>();
    const inScenario = !('random' in battle);
    const matches = inScenario && battle.matches;
    const file = 'random' in battle ? battle.random : battle.scenario;
    let difference;

    try {
      difference = replay(showdown, scenario, recording, (played, names) => {
        watchUses(played, showdown, withoutCode, effect => mattered.add(effect));
        watchOutcomes(played, names, moves, outcome =>
          addOutcome(outcomes, outcome, inScenario, matches),
        );
      });
    } catch (error) {
      throw new Error(`${file}: ${(error as Error).message}`, { cause: error });
    }

    if (difference) {
      throw new Error(`${file} doesn't play back as recorded: ${difference}`);
    }

    // One at a time, because the counts are for everything since the last battle.
    // oxlint-disable-next-line no-await-in-loop
    const ran = await counter.ran();
    addRan(total, ran);

    if (!('random' in battle)) {
      addRan(inScenarios, ran);
    }

    if (matches) {
      addRan(inMatching, ran);
    }

    const used = new Set([
      ...callbacks.filter(c => hasRun(ran, c.place)).map(c => c.effect),
      ...mattered,
    ]);

    for (const effect of used) {
      const count = uses.get(effect) ?? { scenarios: [], random: 0 };

      if ('random' in battle) {
        count.random += 1;
      } else {
        count.scenarios.push(battle.name);
      }

      uses.set(effect, count);
    }
  }

  counter.stop();
  return {
    generation: showdown.Dex.mod('champions').gen,
    callbacks,
    withoutCode: [...withoutCode],
    handledElsewhere: handledElsewhere(withoutCode, functions, showdown.Dex.mod('champions')),
    engine,
    uses,
    ran: total,
    ranInScenarios: inScenarios,
    ranInMatching: inMatching,
    outcomes,
  };
}

if (!isMainThread) {
  // This rule is about browser windows; a thread's port has no origin.
  // oxlint-disable-next-line unicorn/require-post-message-target-origin
  parentPort?.postMessage(await measure(workerData as Job));
}
