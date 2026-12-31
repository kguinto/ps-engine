// Checks that a rewrite of a scenario still tests what the scenario did, for make-legal.ts, and
// records the first that does.
//
// The two battles having the same outline (battle-outline.ts) isn't enough: what a scenario tests
// is Showdown's code. So both are played again with Node's coverage on, as `parity coverage` does,
// and everything of these that ran for the scenario has to run for the rewrite:
// - each block of the code of every effect the scenario names as a subject, and each way that
//   effect's rolls went;
// - each block of every other effect's code, unless that effect was only there with a move or
//   ability that was replaced;
// - each block of the battle engine's code, except the two that only a small team runs,
//   those that only put things in order, those that only ran while a filler that was replaced
//   was used (filler-stretches.ts), and, where the rewrite brings in a replacement the scenario
//   had nobody for, those that pass over a fainted Pokémon.
//
// So a rewrite can still lose a few blocks of the battle engine, which other scenarios have to run.
// `parity coverage` counts them over every scenario, and CI fails if one is lost.
//
// A rewrite written by hand (hand-rewrite.ts) is checked the same way, except that what's gone is
// what no Pokémon in it has, wherever it was (replaced-effects.ts), it may always pass over a
// fainted Pokémon, and its log has to have its `expect` as the person wrote it. Where a rewrite
// make-legal found that doesn't record or lacks its `expect` is a fault here, one written by hand
// is only refused. A kept one gets what the report says of it in place of notes, which are by
// place.
//
// It's a program of its own because measuring turns V8's optimizing compilers off for the whole
// process, which would make looking for rewrites (legal-search.ts) three times as slow, and has
// to start before Showdown is loaded.
//
// usage: node parity/harness/src/kept-code.ts <versions> <game data> <parity folder>
//          <rewrites folder> <part> <parts>
//
// <versions> is JSON: the Showdown builds there are, oldest first. <game data> is ps-data's `data`
// folder. The rewrites folder has what make-legal.ts wrote for each scenario, which this replaces
// with the rewrite it chose and its recording, or with why it chose none.

import { createHash } from 'node:crypto';
import { globSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { changedUses, useNotes, watchBattleUses } from './battle-uses.ts';
import type { BattleUse } from './battle-uses.ts';
import { buildFor, readBuilds } from './builds.ts';
import type { Build } from './builds.ts';
import { missing, recordAndCheck, recordingText } from './checked-recording.ts';
import { addRan, BlockCounter, missedBlocks } from './code-blocks.ts';
import type { Ran } from './code-blocks.ts';
import { abilitiesItemsAndMoves, effectCallbacks } from './effects.ts';
import { effectsWithoutCode, watchUses } from './effects-without-code.ts';
import { handReport } from './hand-rewrite.ts';
import type { HandReport } from './hand-rewrite.ts';
import { ENGINE as ENGINE_CODE, engineCallbacks } from './engine-code.ts';
import type { Rewrite } from './legal-search.ts';
import type { Located } from './measure.ts';
import {
  finishStretches,
  onlyDuring,
  replacedFillers,
  watchStretches,
} from './filler-stretches.ts';
import type { Stretch } from './filler-stretches.ts';
import { ENGINE as ENGINE_ROLLS, watchOutcomes } from './outcomes.ts';
import { replay } from './playback.ts';
import { absentEffects, absentFillers } from './replaced-effects.ts';
import { readingNotes } from './rewritten-text.ts';
import type { Recording, Scenario } from './scenario.ts';
import { loadShowdown } from './showdown.ts';
import type { Showdown } from './showdown.ts';

/** What one battle ran. */
interface Tested {
  ran: Ran;
  /** The effects with no code of their own that did something. */
  used: Set<string>;
  /** Each answer to a roll's question, such as `item:focusband focusband true`. */
  answers: Set<string>;
  /** What it used of the Pokémon that the scenario had. */
  uses: BattleUse[];
  /** What ran, by the move being used. */
  stretches: Stretch[];
}

/** A build of Showdown that battles are measured on. */
interface Measuring {
  showdown: Showdown;
  located: Located[];
  withoutCode: Set<string>;
  moves: Set<string>;
}

/** The moves and abilities a rewrite replaced, such as `ability:levitate`, that the scenario
 * isn't about. */
function replacedIn(before: Scenario, after: Scenario): Set<string> {
  const subjects = new Set(before.subjects);
  const replaced = before.players.flatMap(({ team }, side) =>
    team.flatMap(({ ability, moves }, i) => {
      const now = after.players[side]?.team[i];
      return [
        ...(now?.ability === ability ? [] : [`ability:${ability}`]),
        ...moves.filter(move => !now?.moves.includes(move)).map(move => `move:${move}`),
      ];
    }),
  );
  return new Set(replaced.filter(effect => !subjects.has(effect)));
}

/**
 * Blocks that hardly run, or can't, once sides have as many Pokémon as they legally must: passing
 * over a side with nobody to send in, and writing in Showdown's own input log that a side brought
 * just one Pokémon.
 */
const SMALL_TEAM = new Set([
  'engine:battle checkFainted: continue;',
  // oxlint-disable-next-line no-template-curly-in-string -- it's Showdown's code
  'engine:side getChoice: case "team": return `team ${action.pokemon.position + 1}`;',
]);

/**
 * What Showdown runs for a Pokémon that has fainted and stays in its place because nobody can
 * replace it: passing over it as a turn ends, and passing for it as its side chooses. A full team
 * replaces it, so this only runs in a battle where a side has run out.
 */
const FAINTED_IN_PLACE = new RegExp(
  '^engine:(?:battle (?:endTurn|debug|singleEvent)|side (?:getChoiceIndex|choosePass)' +
    '|pokemon (?:isLastActive|ignoringAbility|getLastAttackedBy)): ',
);

/** Methods that put things in order, where a tie that no longer happens runs less. Whether the
 * order is the same shows in the battle's outline, and so do its ties if it's about one. */
const ORDERING = /^engine:(?:battle (?:comparePriority|speedSort)|queue insertChoice): /;

/** Measures battles on each build they need. */
class KeptCode {
  readonly #counter: BlockCounter;

  readonly #builds: Build[];

  readonly #gameData: string;

  readonly #measuring = new Map<string, Measuring>();

  readonly #texts = new Map<string, string>();

  constructor(counter: BlockCounter, builds: Build[], gameData: string) {
    this.#counter = counter;
    this.#builds = builds;
    this.#gameData = gameData;
  }

  /** The build a scenario is played on, with where the code to measure is. */
  #on(scenario: Scenario): Measuring & { build: Build } {
    const build = buildFor(this.#builds, scenario);
    const key = `${build.commit} ${scenario.regulation}`;
    const known = this.#measuring.get(key);

    if (known) {
      return { ...known, build };
    }

    const showdown = loadShowdown(build.dir);
    // An older build doesn't have everything ps-data does.
    const effects = effectCallbacks(showdown, this.#gameData, []);
    const functions = [...effects, ...engineCallbacks(showdown, scenario.regulation)];
    const places = this.#counter.locate(functions.map(f => f.run));
    const listed = abilitiesItemsAndMoves(this.#gameData);
    const measuring = {
      showdown,
      located: functions.flatMap(({ effect, name }, i) => {
        const place = places[i];
        return place ? [{ effect, name, place }] : [];
      }),
      withoutCode: effectsWithoutCode(listed, effects),
      moves: new Set(listed.filter(effect => effect.startsWith('move:'))),
    };
    this.#measuring.set(key, measuring);
    return { ...measuring, build };
  }

  /** The text of a script that's measured. */
  #text(file: string): string {
    const text = this.#texts.get(file) ?? readFileSync(file, 'utf8');
    this.#texts.set(file, text);
    return text;
  }

  /** How many blocks of its subjects' code a battle ran, and answers to their rolls. */
  #subjectsRan(on: Measuring, tested: Tested, subjects: string[] = []): HandReport['subjects'] {
    const named = new Set(subjects);
    const generation = on.showdown.Dex.mod('champions').gen;
    const blocks = on.located
      .filter(({ effect }) => named.has(effect))
      .flatMap(({ place }) => {
        const ran = tested.ran.get(place.file);
        const text = this.#text(place.file);
        // Every block, since nothing counts as having run.
        return missedBlocks(text, new Uint8Array(text.length), place, generation).filter(
          ({ start, end }) => ran?.subarray(start, end).includes(1),
        );
      });
    const answers = [...tested.answers].filter(answer => named.has(answer.split(' ')[0] ?? ''));
    return { names: subjects, blocks: blocks.length, answers: answers.length };
  }

  /** What a recorded battle runs. */
  #test(on: Measuring, scenario: Scenario, recording: Recording, members: number[]): Tested {
    // Whatever ran before this battle.
    this.#counter.ran();
    const used = new Set<string>();
    const answers = new Set<string>();
    let uses: BattleUse[] = [];
    let stretches: Stretch[] = [];
    const ranSoFar = () => this.#counter.ran();
    const difference = replay(on.showdown, scenario, recording, (battle, names) => {
      watchUses(battle, on.showdown, on.withoutCode, effect => used.add(effect));
      watchOutcomes(battle, names, on.moves, ({ effect, question, answer }) => {
        answers.add(`${effect} ${question} ${answer}`);
      });
      // Last, since those tell effects by their code, and this wraps abilities'.
      uses = watchBattleUses(battle, members);
      stretches = watchStretches(battle, members, ranSoFar);
    });

    if (difference) {
      throw new Error(`it doesn't play back as recorded: ${difference}`);
    }

    finishStretches(stretches, ranSoFar);
    const ran: Ran = new Map();

    for (const stretch of stretches) {
      addRan(ran, stretch.ran);
    }

    return { ran, used, answers, uses, stretches };
  }

  /**
   * What the scenario tested that the rewrite doesn't.
   *
   * @param gone - the effects that were only there with a move or ability that was replaced
   * @param fillers - the fillers that were replaced, as filler-stretches.ts names their uses
   */
  #lost(
    on: Measuring,
    before: Tested,
    after: Tested,
    gone: Set<string>,
    fillers: Set<string>,
  ): string[] {
    const generation = on.showdown.Dex.mod('champions').gen;
    const blocks = on.located
      .filter(({ effect }) => !gone.has(effect))
      .flatMap(({ effect, name, place }) => {
        const [then, now] = [before.ran.get(place.file), after.ran.get(place.file)];

        if (!then?.subarray(place.start, place.end).includes(1)) {
          return [];
        }

        const text = this.#text(place.file);
        const none = new Uint8Array(text.length);
        // The engine's code that only a replaced filler's use ran went with it.
        const fillersOnly = (block: { start: number; end: number }) =>
          effect.startsWith(ENGINE_CODE) &&
          onlyDuring(before.stretches, fillers, { file: place.file, ...block });
        return missedBlocks(text, now ?? none, place, generation)
          .filter(({ start, end }) => then.subarray(start, end).includes(1))
          .filter(block => !fillersOnly(block))
          .map(missed => `${effect} ${name}: ${missed.name}`)
          .filter(block => !SMALL_TEAM.has(block) && !ORDERING.test(block));
      });
    const answers = [...before.answers].filter(
      answer =>
        !after.answers.has(answer) &&
        !gone.has(answer.split(' ')[0] as string) &&
        // Every damage roll comes up somewhere, and which one it was says nothing.
        !answer.startsWith(`${ENGINE_ROLLS} damage `),
    );
    const uses = [...before.used].filter(effect => !after.used.has(effect) && !gone.has(effect));
    return [...blocks, ...answers.map(a => `roll ${a}`), ...uses.map(u => `${u} doing something`)];
  }

  /**
   * The first of a scenario's rewrites that tests all it did, recorded.
   *
   * @param hand - for a rewrite written by hand, why
   */
  choose(
    original: { scenario: Scenario; recording: Recording },
    rewrites: Scenario[],
    hand?: { why: string },
  ): Rewrite {
    const on = this.#on(original.scenario);
    const members = original.scenario.players.map(({ team }) => team.length);
    const before = this.#test(on, original.scenario, original.recording, members);
    let detail = '';

    for (const scenario of rewrites) {
      const text = `${JSON.stringify(scenario, null, 2)}\n`;
      let recording: Recording;

      try {
        recording = recordAndCheck(on.showdown, scenario, {
          showdown: on.build.commit,
          scenario: createHash('sha256').update(text).digest('hex'),
        });
      } catch (error) {
        if (!hand) {
          throw error;
        }

        return { reason: "the hand rewrite can't be recorded", detail: (error as Error).message };
      }

      const absent = missing(scenario, recording);

      if (absent.length > 0 && hand) {
        return {
          reason: "the hand rewrite's log lacks what it expects",
          detail: absent.join('\n'),
        };
      }

      if (absent.length > 0) {
        throw new Error(`the rewrite's log doesn't have ${absent.join(', ')}`);
      }

      // One at a time, because what ran is everything since the last battle.
      const after = this.#test(on, scenario, recording, members);
      const gone = (hand ? absentEffects : replacedIn)(original.scenario, scenario);
      const replaced =
        hand !== undefined || scenario.choices.length > original.scenario.choices.length;
      const fillers = (hand ? absentFillers : replacedFillers)(original.scenario, scenario);
      const lost = this.#lost(on, before, after, gone, fillers).filter(
        block => !replaced || !FAINTED_IN_PLACE.test(block),
      );

      if (lost.length === 0 && hand) {
        const subjects = this.#subjectsRan(on, before, original.scenario.subjects);
        const report = handReport(hand.why, original, { scenario, recording }, subjects);
        const made = { scenario, recording, text, recording_text: recordingText(recording) };
        return { ...made, notes: [], hand: report };
      }

      if (lost.length === 0) {
        const notes = [
          ...readingNotes(original.scenario, scenario),
          ...useNotes(changedUses(before.uses, after.uses), ({ side, member }) => {
            const { species = '' } = scenario.players[side]?.team[member] ?? {};
            return on.showdown.Dex.mod('champions').species.get(species).name;
          }),
        ];
        return { scenario, recording, text, recording_text: recordingText(recording), notes };
      }

      detail ||= lost.join('\n');
    }

    const reason = hand
      ? 'the hand rewrite no longer runs all it did'
      : 'it no longer runs all it did';
    return { reason, detail };
  }
}

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const [versions, gameData = '', parity = '', folder = '', part = '0', parts = '1'] =
  process.argv.slice(2);
// Before Showdown is loaded, or its code isn't counted.
const kept = new KeptCode(BlockCounter.start(), readBuilds(versions), gameData);
const read = (kind: string, name: string): unknown =>
  JSON.parse(readFileSync(join(parity, kind, `${name}.json`), 'utf8'));

// Each process takes every nth file.
const files = globSync('*/*.json', { cwd: folder })
  .toSorted()
  .filter((_, i) => i % Number(parts) === Number(part));

for (const path of files) {
  const name = path.slice(0, -'.json'.length);
  const file = join(folder, path);
  const found = JSON.parse(readFileSync(file, 'utf8')) as Rewrite;

  if ('rewrites' in found) {
    const original = {
      scenario: read('scenarios', name) as Scenario,
      recording: read('recordings', name) as Recording,
    };
    const chosen = kept.choose(original, found.rewrites, found.hand);
    writeFileSync(file, JSON.stringify(chosen));
  }
}
