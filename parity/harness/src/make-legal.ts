// Looks for a rewrite of each scenario in which both teams are legal, as Showdown's own team
// validator judges them for the scenario's format and patch: species, abilities, moves, items,
// Stat Points, Species Clause, Item Clause and six Pokémon on each side.
//
// It changes as little as it can, and only gives a rewrite that plays the same: legal-search.ts
// says how. Nothing here writes to `parity/scenarios`. `cargo xtask parity make-legal` runs it, then
// kept-code.ts, which checks that a rewrite runs the same code of Showdown's, then the checker,
// and only copies a rewrite over its scenario if the engine matches it.
//
// The same scenarios and seed always give the same rewrites. The seed only decides which quiet
// Pokémon fill the teams.
//
// usage: node parity/harness/src/make-legal.ts <versions> <parity folder> <rewrites folder>
//          <seed> <scenario>...
//
// <versions> is JSON: the Showdown builds there are, oldest first. A scenario is its name, such as
// `turn/leftovers-fastest-first`, and gets a file by that name in the rewrites folder
// (`Rewrite` in legal-search.ts).

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { buildFor, readBuilds } from './builds.ts';
import { findLegalTeams, isLegal } from './legal-search.ts';
import type { Rewrite } from './legal-search.ts';
import { LegalPool } from './legal-pool.ts';
import type { Recording, Scenario } from './scenario.ts';
import { loadShowdown } from './showdown.ts';

process.on('uncaughtException', error => {
  console.error(error.stack ?? error.message);
  process.exitCode = 1;
});

const [versions, parity = '', folder = '', seed = '0', ...names] = process.argv.slice(2);
const builds = readBuilds(versions);
const pools = new Map<string, LegalPool>();
const read = (kind: string, name: string): unknown =>
  JSON.parse(readFileSync(join(parity, kind, `${name}.json`), 'utf8'));

for (const name of names) {
  const scenario = read('scenarios', name) as Scenario;
  const recording = read('recordings', name) as Recording;
  const build = buildFor(builds, scenario);
  const showdown = loadShowdown(build.dir);
  const { regulation, game_type: gameType } = scenario;
  const key = `${build.commit} ${regulation} ${gameType}`;
  const pool = pools.get(key) ?? new LegalPool(showdown, regulation, gameType);
  pools.set(key, pool);
  const found: Rewrite = isLegal(pool, scenario)
    ? { reason: 'already legal', detail: '' }
    : findLegalTeams(showdown, pool, { name, scenario, recording }, Number(seed));
  const file = join(folder, `${name}.json`);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, JSON.stringify(found));
}
