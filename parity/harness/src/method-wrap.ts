// Puts a wrapper around a method of one Showdown object, for the harness's watchers: the
// names.ts parts, the viewer's tracers (trace.ts, accuracy.ts, damage.ts and speed.ts) and the
// coverage watchers (outcomes.ts, pairs.ts, effect-calls.ts, effects-without-code.ts).
//
// `wrapMethod` replaces the method on that object with one that calls the wrapper, handing
// it the original, which takes arguments, and the call's arguments as one array, so a
// wrapper can read them by place and call the original with different ones, as
// effect-calls.ts does with `singleEvent`. `wrapCall` is built on it for wrappers that only
// ever call the original as it was called: it hands them the original already bound to the
// call's arguments, `() => unknown`, and the arguments spread, so each can be given a name
// and a type in the wrapper's own parameters. That costs one more function call each time
// the method runs.
//
// Wrapping the same method twice nests the wrappers: the later one runs outside the earlier.
// So the order in which they go on is part of what the harness records, and names.ts and the
// recorder keep it.

/**
 * Replaces a method with one that calls `f` with the original and the call's arguments as
 * an array. Use it when a wrapper reads the arguments by place or calls the original with
 * other ones.
 */
export function wrapMethod(
  owner: object,
  method: string,
  f: (original: (...args: unknown[]) => unknown, args: unknown[]) => unknown,
) {
  const methods = owner as Record<string, (...args: unknown[]) => unknown>;
  const original = methods[method];

  if (!original) {
    throw new Error(`Showdown has no ${method}`);
  }

  methods[method] = (...args) => f((...a) => original.apply(owner, a), args);
}

/**
 * Replaces a method with one that calls `f` with the original, already bound to the call's
 * arguments, and the arguments spread. Use it when a wrapper only calls the original as it
 * was called, and wants to name and type the arguments in its own parameters.
 */
export function wrapCall(
  owner: object,
  method: string,
  f: (original: () => unknown, ...args: never[]) => unknown,
) {
  wrapMethod(owner, method, (original, args) => f(() => original(...args), ...(args as never[])));
}
