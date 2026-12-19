// Writes the first numbers of Showdown's random number generators, for the Rust
// versions to be tested against.
//
// usage: node harness/src/rng-reference.ts <Showdown build> > parity/reference/rng.json

import { createRequire } from 'node:module';

/** The parts of Showdown's PRNG used here. */
interface Prng {
  rng: { next(): number };
  getSeed(): string;
  random(from: number, to?: number): number;
  randomChance(numerator: number, denominator: number): boolean;
  shuffle(items: number[], start?: number, end?: number): void;
}

const [dir] = process.argv.slice(2);
if (!dir) throw new Error('usage: rng-reference.ts <Showdown build>');
const { PRNG } = createRequire(import.meta.url)(`${dir}/dist/sim/prng`) as {
  PRNG: new (seed: string) => Prng;
};

const repeat = <T>(n: number, f: () => T) => Array.from({ length: n }, f);

const numbers = (seed: string, count: number) => {
  const prng = new PRNG(seed);
  const first = prng.getSeed();
  return { seed, first, numbers: repeat(count, () => prng.rng.next()), last: prng.getSeed() };
};

const helpers = (seed: string) => {
  const prng = new PRNG(seed);
  return {
    seed,
    random: repeat(50, () => prng.random(100)),
    range: repeat(50, () => prng.random(85, 101)),
    chance: repeat(50, () => prng.randomChance(1, 3)),
    shuffle: repeat(20, () => {
      const items = [0, 1, 2, 3, 4, 5];
      prng.shuffle(items);
      return items;
    }),
    shufflePart: repeat(20, () => {
      const items = [0, 1, 2, 3, 4, 5];
      prng.shuffle(items, 1, 4);
      return items;
    }),
  };
};

const sodium = 'sodium,0123456789abcdef0123456789abcdef';
const gen5 = 'gen5,0123456789abcdef';
const reference = {
  generators: [
    numbers(sodium, 1000),
    numbers(gen5, 1000),
    // Every way of writing a seed that Showdown accepts.
    ...[
      `sodium,${'fedcba98'.repeat(8)}`,
      `sodium,${'ff'.repeat(32)}`,
      'sodium,',
      'sodium,1',
      'sodium,abc',
      'sodium,ABCDEF',
      'gen5,0000000000000000',
      'gen5,ffffffffffffffff',
      'gen5,FEDCBA9876543210',
      '1,2,3,4',
      '65535,65535,65535,65535',
    ].map(seed => numbers(seed, 20)),
  ],
  helpers: [helpers(sodium), helpers(gen5)],
};
// One line per entry, so that changes can be read.
const lines = (items: unknown[]) => items.map(item => `  ${JSON.stringify(item)}`).join(',\n');
console.log(
  `{"generators": [\n${lines(reference.generators)}\n],\n"helpers": [\n${lines(reference.helpers)}\n]}`,
);
