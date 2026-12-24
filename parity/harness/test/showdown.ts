// Loads the Showdown build that the tests run on: the newest patch's, found with
// `cargo xtask showdown path`. Run `cargo xtask showdown fetch` first. Builds are in
// folders named for their commit, `.cache/showdown/<commit>/`.

import { execFileSync } from 'node:child_process';
import { basename } from 'node:path';

import { loadShowdown } from '../src/showdown.ts';

const path = execFileSync('cargo', ['xtask', 'showdown', 'path'], { encoding: 'utf8' }).trim();

/** The newest patch's build, from `cargo xtask showdown fetch`. */
export const showdown = loadShowdown(path);

/** The commit of {@link showdown}, as recordings name it. */
export const showdownCommit = basename(path);
