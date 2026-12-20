// Loads the Showdown build that the tests run on.

import { execFileSync } from 'node:child_process';

import { loadShowdown } from '../src/showdown.ts';

/** The newest patch's build, from `cargo xtask showdown fetch`. */
export const showdown = loadShowdown(
  execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim(),
);
