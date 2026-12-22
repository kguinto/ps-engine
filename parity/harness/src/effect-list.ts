// Writes the engine's list of effects that have code, `crates/ps-engine/effects-with-code.txt`,
// for coverage.ts. The engine reads it when it's built, to tell an effect that it hasn't
// ported, which has to stop a battle, from one with nothing to port.
//
// An effect has code if it has a function of its own in Showdown (effects.ts), or if it's an
// ability or item that Showdown handles elsewhere, such as Levitate in its battle engine
// (effects-without-code.ts). Exclusions don't apply: a team can bring an effect that no
// Pokémon in ps-data has, such as Dancer, and the engine must still refuse it.
//
// A move with no function of its own isn't listed, even if other code names it: what it does
// is in its data, and code that names it belongs to whatever does the naming.

import { writeFileSync } from 'node:fs';

import type { Callback } from './effects.ts';

const HEADER = `# Effects that have code in Showdown, one on each line, in order.
# Written by \`cargo xtask parity coverage\`; don't edit it by hand.
`;

/** Writes the list to `file`: the effects of `callbacks`, and `handledElsewhere`. */
export function writeEffectList(
  file: string,
  callbacks: Pick<Callback, 'effect'>[],
  handledElsewhere: string[],
) {
  const effects = new Set([...callbacks.map(({ effect }) => effect), ...handledElsewhere]);
  // Plain code-unit order, which is also the order Rust compares strings in.
  const sorted = [...effects].toSorted((a, b) => (a < b ? -1 : 1));
  writeFileSync(file, `${HEADER}${sorted.map(effect => `${effect}\n`).join('')}`);
}
