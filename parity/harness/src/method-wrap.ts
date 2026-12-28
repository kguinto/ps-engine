// The `wrap` that names.ts's parts use to put themselves around a method of one battle.
//
// It replaces the method on that object with one that calls the wrapper, handing it the
// original already bound to the call's arguments, `() => unknown`, and then the arguments
// themselves, spread. calculation.ts has a `wrap` of its own for the viewer's traces, which
// hands its wrapper an original that takes arguments and the arguments as one array, so a
// trace can call the original with different ones. The two are kept apart because their
// wrappers are written for those shapes; one could likely serve both, but that's a change
// to every caller of one of them, not part of moving this out of names.ts.
//
// Wrapping the same method twice nests the wrappers: the later one runs outside the earlier.

/** Replaces a method with one that calls `f`, which calls the original. */
export function wrap(
  owner: object,
  method: string,
  f: (original: () => unknown, ...args: never[]) => unknown,
) {
  const methods = owner as Record<string, (...args: never[]) => unknown>;
  const original = methods[method];

  if (!original) {
    throw new Error(`Showdown has no ${method}`);
  }

  methods[method] = (...args) => f(() => original.apply(owner, args), ...args);
}
