// Checks the harness itself. For each battle number, it makes up a random battle,
// records it, plays it again from the recorded numbers, and expects exactly the
// same recording.
//
// It fails if a battle doesn't play back the same, or if it gives the same roll
// name twice: the engine is told each answer by name, so a repeated name would be
// ambiguous. With VERBOSE set, it also counts each kind of name, and each tie that
// has no name.
//
// `cargo xtask harness check` runs it on every Showdown version that's built.
//
// usage: node parity/harness/src/check.ts <Showdown build> <regulation> [count] [first]

import { randomScenario } from './random.ts';
import { record, replay } from './recorder.ts';
import { loadShowdown } from './showdown.ts';

const [dir, regulation, count = '100', first = '1'] = process.argv.slice(2);

if (!dir || !regulation) {
  throw new Error('usage: check.ts <Showdown build> <regulation> [count] [first]');
}

const showdown = loadShowdown(dir);

const totals = { finished: 0, steps: 0, turns: 0, numbers: 0, rolls: 0, named: 0 };
const named = new Map<string, number>();
const unnamed = new Map<string, number>();
const problems: string[] = [];
const add = (counts: Map<string, number>, key: string) =>
  counts.set(key, (counts.get(key) ?? 0) + 1);
const started = performance.now();

for (let n = Number(first); n < Number(first) + Number(count); n += 1) {
  try {
    const scenario = randomScenario(showdown, regulation, n);
    const recording = record(showdown, scenario, { showdown: '', scenario: '' });
    const difference = replay(showdown, scenario, recording);

    if (difference) {
      problems.push(`battle ${n}: ${difference}`);
    }

    if (recording.winner !== null) {
      totals.finished += 1;
    }

    totals.turns += recording.steps.at(-1)?.state.turn ?? 0;
    // The engine is given each answer by name, so a name used twice would be ambiguous.
    const seen = new Set<string>();

    for (const step of recording.steps) {
      totals.steps += 1;
      totals.numbers += step.numbers.length;
      totals.rolls += step.rolls.length;
      totals.named += Object.keys(step.named).length;

      for (const name of Object.keys(step.named)) {
        if (seen.has(name)) {
          problems.push(`battle ${n}: ${name} is used twice`);
        }

        seen.add(name);
        const kind = name.split(':').slice(1);
        const shape = kind.map(part =>
          part
            .replace(/^p[12][ab]$/, 'POS')
            .replace(/-p[12][ab]/, '-POS')
            .replace(/\d+$/, 'N'),
        );

        if (shape[0] === 'POS' && shape.length > 2) {
          shape[1] = 'EFFECT';
        }

        add(named, shape.join(':'));
      }

      for (const { event } of step.unnamed) {
        if (event.endsWith(' again)')) {
          problems.push(`battle ${n}: ${event}`);
        } else {
          add(unnamed, event);
        }
      }
    }
  } catch (error) {
    problems.push(
      `battle ${n}: ${error instanceof Error ? error.message.split('\n')[0] : String(error)}`,
    );
  }
}

const sorted = (counts: Map<string, number>) => [...counts].toSorted(([, a], [, b]) => b - a);
console.log(`${count} battles in ${((performance.now() - started) / 1000).toFixed(1)} s`, totals);

if (process.env['VERBOSE']) {
  for (const [name, n] of sorted(named)) {
    console.log(`  ${n}\t${name}`);
  }

  console.log('ties without a name:');

  for (const [event, n] of sorted(unnamed)) {
    console.log(`  ${n}\t${event}`);
  }
}

for (const problem of problems.slice(0, 20)) {
  console.log(problem);
}

if (problems.length > 0) {
  console.log(`${problems.length} battles didn't replay`);
  process.exitCode = 1;
}
