// The files that make-legal.ts, kept-code.ts and `cargo xtask parity make-legal` pass on to each
// other: one for each scenario, in a folder of their own, at the scenario's own path.
//
// make-legal.ts writes the rewrites it found, or why there are none. kept-code.ts puts the one it
// chose in their place, recorded, or why it chose none. xtask then has the checker play it on the
// engine, and copies it over the scenario.

import { globSync } from 'node:fs';
import { join } from 'node:path';

import type { Recording, Scenario } from './scenario.ts';

/** How far a scenario has got. */
export type Rewrite =
  | { rewrites: Scenario[] }
  | {
      scenario: Scenario;
      recording: Recording;
      /** What goes in the scenario's file, which the recording has the hash of. */
      text: string;
      /** What goes in the recording's file. */
      recording_text: string;
      /** What to look at when reading it. */
      notes: string[];
    }
  | { reason: string; detail: string };

/** One part of the files in a folder, shared out evenly, with their scenarios' names. */
export const rewriteFiles = (folder: string, part: number, parts: number) =>
  globSync('*/*.json', { cwd: folder })
    .toSorted()
    .filter((_, i) => i % parts === part)
    .map(file => ({ name: file.slice(0, -'.json'.length), file: join(folder, file) }));
