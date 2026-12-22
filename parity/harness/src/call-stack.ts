// Showdown's part of the call stack at the moment it's taken, for the parity viewer to show
// which of Showdown's code made a roll. The tracer (trace.ts) takes one for each roll.
//
// It reads the text of a new `Error`'s stack, since that's where Node applies source maps:
// loading a build (showdown.ts) turns them on, so the frames name Showdown's TypeScript. Only
// frames in Showdown's `sim/` and `data/` are kept, which leaves out the harness's wrappers
// around Showdown's methods, and everything that called Showdown. A frame of the built
// JavaScript in `dist/` means the source maps were off when the build was loaded, so the line
// numbers would be the wrong file's, and that's an error rather than a stack that misleads.
//
// Taking every frame, not V8's usual 10, matters: the harness's wrappers sit between
// Showdown's frames, and the frames that say why a roll was made are often far down.

import type { StackFrame } from './scenario.ts';

/** `at <call> (<file>:<line>:<column>)`, or without the call and brackets. */
const FRAME = /^ {4}at (?:(?<call>.+) \()?(?<path>.+):(?<line>\d+):\d+\)?$/;

/** Showdown's own frames of the current call stack, innermost first. `dir` is where the
 * build is, as Node names the files it loads: absolute, with no links. There has to be at
 * least one, since this is for code that Showdown called. */
export function showdownStack(dir: string): StackFrame[] {
  const limit = Error.stackTraceLimit;
  Error.stackTraceLimit = Infinity;
  let stack: string;

  try {
    stack = new Error().stack ?? '';
  } finally {
    Error.stackTraceLimit = limit;
  }

  const root = `${dir}/`;
  const frames = stack.split('\n').flatMap(text => {
    const { call, path, line } = FRAME.exec(text)?.groups ?? {};

    if (path === undefined || line === undefined || !path.startsWith(root)) {
      return [];
    }

    const file = path.slice(root.length);

    if (file.startsWith('dist/')) {
      throw new Error(
        `Showdown was loaded without source maps, so its stack names ${file}, not its source`,
      );
    }

    return /^(?:sim|data)\//.test(file)
      ? [{ call: call ?? '(anonymous)', file, line: Number(line) }]
      : [];
  });

  if (frames.length === 0) {
    throw new Error(`no frame of the call stack is in Showdown's code, in ${dir}`);
  }

  return frames;
}
