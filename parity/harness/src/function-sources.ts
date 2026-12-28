// Writes the source of every function of Showdown's that coverage measures, for
// `cargo xtask parity showdown-changes`, which hashes it to tell when Showdown changes code the
// engine has ported.
//
// The functions are found exactly as coverage finds them (measure.ts): every function of every
// effect (effects.ts), then every method of the battle engine and handler of the regulation's
// rules (engine-code.ts). Exclusions aren't applied here: xtask reads them itself.
//
// The source is `Function.prototype.toString` of the function in the build, which is exactly
// what the build's JavaScript has. That keeps some of Showdown's comments, such as those in the
// Battle constructor (dist/sim/battle.js) and in Encore's condition
// (dist/data/mods/champions/moves.js), so a change to only a comment can raise a false alarm.
// It isn't normalized here: xtask does that, so the rule is in one place.
//
// usage: node parity/harness/src/function-sources.ts <showdown> <game data> <regulation> <output>
//
// <showdown> is a build's folder. <game data> is ps-data's `data` folder. <output> gets a JSON
// array of `{ effect, name, source }`, in the order coverage lists them.

import { writeFileSync } from 'node:fs';

import { effectCallbacks } from './effects.ts';
import { engineCallbacks } from './engine-code.ts';
import { loadShowdown } from './showdown.ts';

const [dir, gameData, regulation, output] = process.argv.slice(2);

if (!dir || !gameData || !regulation || !output) {
  throw new Error('usage: function-sources.ts <showdown> <game data> <regulation> <output>');
}

const showdown = loadShowdown(dir);
const functions = [
  ...effectCallbacks(showdown, gameData),
  ...engineCallbacks(showdown, regulation),
].map(({ effect, name, run }) => ({
  effect,
  name,
  source: Function.prototype.toString.call(run),
}));
writeFileSync(output, JSON.stringify(functions));
