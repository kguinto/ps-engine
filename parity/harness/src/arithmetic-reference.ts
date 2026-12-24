// Records how Showdown turns a random number into a result.
//
// Showdown never uses a random number directly. It draws a 32-bit number and
// converts it. For example:
// - random(16) picks a damage roll from 16 options.
// - randomChance(3, 10) decides whether a 30% chance happens.
// - sample picks one item from a list.
//
// Recordings store the raw numbers Showdown drew. The engine replays them, so it
// has to convert each number exactly as Showdown does. If it's off by one, the
// same number can give a different damage roll, or a hit instead of a miss.
//
// This script tries the numbers where a result changes from one value to the
// next, since that's where a mistake would show. It also tries the lowest and
// highest numbers.
//
// The Rust tests in crates/ps-engine/src/arithmetic.rs check the engine against
// this output. The output is committed, so those tests don't need Node or
// Showdown. Run this script again only if Showdown changes how it converts
// numbers.
//
// usage: node parity/harness/src/arithmetic-reference.ts "$(cargo xtask showdown path)" \
//          > parity/checker/tests/arithmetic.json
//
// That's the newest patch's build. Every listed version gives the same output.

import { createRequire } from 'node:module';

/** The parts of Showdown's PRNG used here. */
interface Prng {
  rng: { next(): number };
  random(from: number, to?: number): number;
  randomChance(numerator: number, denominator: number): boolean;
  sample<T>(items: readonly T[]): T;
}

const [dir] = process.argv.slice(2);

if (!dir) {
  throw new Error('usage: arithmetic-reference.ts <Showdown build>');
}

const { PRNG } = createRequire(import.meta.url)(`${dir}/dist/sim/prng`) as {
  PRNG: new (seed: string) => Prng;
};

// The seed doesn't matter: `record` replaces the generator's numbers with its own.
const prng = new PRNG('sodium,0');

/** The lowest and highest numbers, and those on each side of a change between `n` results. */
const numbers = (n: number) => {
  // Every change is too many for a large `n`, so take the first, middle and last.
  const changes =
    n <= 256 ? Array.from({ length: n - 1 }, (_, i) => i + 1) : [1, Math.floor(n / 2), n - 1];
  const around = changes.flatMap(k => {
    const first = Math.ceil((k * 2 ** 32) / n);
    return [first - 1, first];
  });
  return [0, ...around, 2 ** 32 - 1];
};

/** What a call gives for each number that could matter, when it picks from `n` results. */
const record = <A, R>(args: A, n: number, call: () => R) => ({
  args,
  results: numbers(n).map(number => {
    prng.rng.next = () => number;
    return [number, call()] as const;
  }),
});

const ranges: [number, number][] = [
  [0, 3],
  [2, 4],
  [2, 5],
  [5, 7],
  [85, 101],
];
const chances: [number, number][] = [
  [0, 100],
  [1, 2],
  [1, 3],
  [1, 8],
  [1, 24],
  [3, 10],
  [33, 100],
  [95, 100],
  [100, 100],
];

const reference = {
  random: [1, 2, 3, 4, 5, 6, 7, 10, 16, 24, 100, 256, 1024, 65536, 2 ** 21].map(n =>
    record(n, n, () => prng.random(n)),
  ),
  range: ranges.map(args => record(args, args[1] - args[0], () => prng.random(...args))),
  chance: chances.map(args => record(args, args[1], () => prng.randomChance(...args))),
  sample: [['a'], ['a', 'b'], ['a', 'b', 'c', 'd', 'e']].map(items =>
    record(items, items.length, () => prng.sample(items)),
  ),
};

// One line per call, so that changes can be read.
const sections = Object.entries(reference).map(
  ([name, cases]) => `"${name}": [\n${cases.map(c => `  ${JSON.stringify(c)}`).join(',\n')}\n]`,
);
console.log(`{${sections.join(',\n')}}`);
