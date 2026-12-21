// Writes the scenarios that come from templates, for effects that all work the same way.
// `cargo xtask parity generate` runs it. Each template in `templates/` has a folder of its own
// in `parity/scenarios/`, which is emptied first, so a scenario that's no longer made goes too.
//
// The scenarios are kept in the repo like any other, and CI checks that they're what this
// makes. They have to be recorded afterwards.
//
// usage: node parity/harness/src/generate.ts <versions> <game data> <scenarios folder>
//
// <versions> is JSON: the Showdown builds there are, oldest first. The newest is used.
// <game data> is ps-data's `data` folder.

import { mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { loadShowdown } from './showdown.ts';
import { megaStoneScenarios } from './templates/mega-stone.ts';

const [versionsJson, gameData, folder] = process.argv.slice(2);

if (!versionsJson || !gameData || !folder) {
  throw new Error('usage: generate.ts <versions> <game data> <scenarios folder>');
}

const versions = JSON.parse(versionsJson) as { dir: string; regulation: string }[];
const version = versions.at(-1);

if (!version) {
  throw new Error('no build of Showdown');
}

const showdown = loadShowdown(version.dir);
const { items } = showdown.Dex.mod('champions');
const gameItems = readdirSync(join(gameData, 'items'))
  .toSorted()
  .map(file => items.get(file.replace(/\.json$/, '')));

const templates = {
  'mega-stone': megaStoneScenarios(showdown, version.regulation, gameItems),
};

for (const [name, scenarios] of Object.entries(templates)) {
  const to = join(folder, name);
  rmSync(to, { recursive: true, force: true });
  mkdirSync(to, { recursive: true });

  for (const [file, scenario] of scenarios) {
    writeFileSync(join(to, `${file}.json`), `${JSON.stringify(scenario, null, 2)}\n`);
  }

  console.log(`${scenarios.size} in ${name}`);
}
