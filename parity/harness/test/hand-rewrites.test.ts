// Tests taking a scenario's rewrite written by hand, as `cargo xtask parity make-legal --hints`
// does, on the newest Showdown that's built: the checks before it's played (hand-rewrite.ts), what
// counts as gone from it (replaced-effects.ts), and kept-code.ts choosing or refusing it.
//
// The scenarios are made here. The original is a small one with sets scenarios used to have, which
// aren't legal; each rewrite has six legal Pokémon a side, and other turns.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';

import { benchMember } from '../src/fillers.ts';
import { handRewrite, readHint } from '../src/hand-rewrite.ts';
import type { HandReport } from '../src/hand-rewrite.ts';
import { LegalPool } from '../src/legal-pool.ts';
import { Picker } from '../src/picker.ts';
import { record } from '../src/recorder.ts';
import { absentEffects, absentFillers } from '../src/replaced-effects.ts';
import type { PokemonSet, Scenario } from '../src/scenario.ts';
import { showdown, showdownCommit } from './showdown.ts';

const regulation = 'M-D';
const pool = new LegalPool(showdown, regulation);

const set = (species: string, moves: string[], more: Partial<PokemonSet> = {}): PokemonSet => ({
  nickname: null,
  species,
  gender: 'M',
  shiny: false,
  ability: 'honeygather',
  item: null,
  nature: 'hardy',
  stat_points: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 },
  moves,
  ...more,
});

/**
 * Leftovers heals a Pokémon that a move hurt, while a Snorlax beside the attacker uses Protect,
 * with sets that aren't legal.
 */
const original = (): Scenario => ({
  about: 'Leftovers heals its holder after a hit',
  subjects: ['item:leftovers'],
  expect: ['|-heal|p2a: Snorlax|', '|switch|p1b: Snorlax|Snorlax, L50, M|235/235'],
  regulation,
  patch: null,
  seed: `sodium,${'1'.padStart(32, '0')}`,
  players: [
    {
      name: 'Red',
      team: [
        set('garchomp', ['dragonclaw', 'nastyplot']),
        set('snorlax', ['protect'], { nature: 'serious' }),
      ],
    },
    {
      name: 'Blue',
      team: [
        set('snorlax', ['nastyplot'], { item: 'leftovers' }),
        set('snorlax', ['nastyplot'], { nature: 'serious' }),
      ],
    },
  ],
  choices: [
    { p1: 'team 12', p2: 'team 12' },
    { p1: 'move 1 1, move 1', p2: 'move 1, move 1' },
  ],
});

/** Four quiet legal Pokémon for a side's bench, always the same. */
function bench(side: number, team: PokemonSet[]): PokemonSet[] {
  const pick = new Picker(showdown, 3, side);
  const all = [...team];

  while (all.length < 6) {
    const taken = new Set(all.map(({ species }) => pool.validator.dex.species.get(species).num));
    all.push(benchMember(pick, pool, taken));
  }

  return all;
}

/** The same, legal and six a side, with a second turn. */
function byHand(): Scenario {
  const scenario = original();
  scenario.expect = ['|-heal|p2a: Snorlax|'];
  scenario.players[0].team = bench(0, [
    set('garchomp', ['dragonclaw', 'swordsdance'], { ability: 'sandveil' }),
    set('snorlax', ['protect', 'rest'], { ability: 'immunity' }),
  ]);
  scenario.players[1].team = bench(1, [
    set('snorlax', ['amnesia'], { ability: 'immunity', item: 'leftovers' }),
  ]);
  scenario.choices = [
    { p1: 'team 1234', p2: 'team 1234' },
    { p1: 'move 1 1, move 1', p2: 'move 1, move 1' },
    { p1: 'move 1 1, move 2', p2: 'move 1, move 1' },
  ];
  return scenario;
}

const recorded = (scenario: Scenario) => record(showdown, scenario, { showdown: '', scenario: '' });

test('a rewrite by hand is checked before it is played', () => {
  const hand = byHand();
  assert.deepEqual(handRewrite(pool, 'item/a', original(), { why: 'w', scenario: hand }), {
    rewrites: [hand],
    hand: { why: 'w' },
  });

  const others = { ...hand, subjects: ['item:leftovers', 'move:protect'] };
  const changed = handRewrite(pool, 'item/a', original(), { why: 'w', scenario: others });
  assert.equal('reason' in changed && changed.reason, 'the hand rewrite changes its subjects');

  // Garchomp is only on one side, but Snorlax is on both.
  const twice = { ...hand, about: 'Leftovers heals Snorlax after a hit' };
  const unclear = handRewrite(pool, 'item/a', original(), { why: 'w', scenario: twice });
  assert.equal('detail' in unclear && unclear.detail.startsWith('it names Snorlax,'), true);
  const once = { ...hand, about: 'Leftovers heals the Pokémon Garchomp hit' };
  assert.ok('rewrites' in handRewrite(pool, 'item/a', original(), { why: 'w', scenario: once }));

  // A hint that can't be used stops the run.
  assert.throws(
    () => handRewrite(pool, 'item/a', original(), { why: 'w', scenario: original() }),
    /item\/a: the hint's teams aren't legal: p1: /,
  );
  const elsewhere = { ...hand, patch: '2026.12.2' };
  assert.throws(
    () => handRewrite(pool, 'item/a', original(), { why: 'w', scenario: elsewhere }),
    /changes patch/,
  );
});

test('a hint file has a why and a whole scenario, and nothing else', t => {
  const folder = mkdtempSync(join(tmpdir(), 'hints-'));
  t.after(() => rmSync(folder, { recursive: true }));

  const hint = (name: string, value: unknown) => {
    const file = join(folder, `${name}.json`);
    writeFileSync(file, typeof value === 'string' ? value : JSON.stringify(value));
    return file;
  };

  const scenario = byHand();
  assert.deepEqual(readHint(hint('good', { why: 'w', scenario })), { why: 'w', scenario });

  for (const [name, value, error] of [
    ['not-json', '{', /not-json.json: isn't JSON/],
    ['list', [], /isn't a hint/],
    ['lost', { why: 'w', scenario, lost: {} }, /has lost: a hint has only `why` and `scenario`/],
    ['places', { why: 'w', places: {} }, /has places/],
    ['no-why', { scenario }, /needs `why`/],
    ['two-lines', { why: 'a\nb', scenario }, /needs `why`/],
    ['no-scenario', { why: 'w' }, /needs `scenario`/],
    ['extra', { why: 'w', scenario: { ...scenario, lost: 1 } }, /has lost, which no scenario/],
    ['short', { why: 'w', scenario: { ...scenario, seed: undefined } }, /lacks seed/],
  ] as const) {
    assert.throws(() => readHint(hint(name, value)), error);
  }
});

test('what a rewrite by hand goes without is what nobody in it has', () => {
  const before = original();
  const after = original();
  const [red, blue] = after.players.map(({ team }) => team) as [PokemonSet[], PokemonSet[]];
  (red[0] as PokemonSet).moves = ['dragonclaw', 'swordsdance'];

  for (const one of blue) {
    one.moves = ['amnesia'];
  }

  for (const one of [...red, ...blue]) {
    one.ability = 'immunity';
  }

  assert.deepEqual([...absentEffects(before, after)].toSorted(), [
    'ability:honeygather',
    'move:nastyplot',
  ]);
  assert.deepEqual([...absentFillers(before, after)].toSorted(), [
    '0 0 nastyplot',
    '1 0 nastyplot',
    '1 1 nastyplot',
  ]);
  // Protect moved to Garchomp is still there, so its code isn't excused.
  (red[0] as PokemonSet).moves = ['dragonclaw', 'protect'];
  (red[1] as PokemonSet).moves = ['rest'];
  assert.equal(absentEffects(before, after).has('move:protect'), false);
  // Nor is Nasty Plot's, now that the Snorlax behind has it.
  (blue[1] as PokemonSet).moves = ['nastyplot'];
  assert.deepEqual([...absentFillers(before, after)], []);
  // A subject is never gone.
  (blue[0] as PokemonSet).item = null;
  assert.equal(absentEffects(before, after).has('item:leftovers'), false);
});

test("a rewrite by hand is kept only if it runs all the scenario's code that it can", t => {
  const folder = mkdtempSync(join(tmpdir(), 'kept-code-'));
  t.after(() => rmSync(folder, { recursive: true }));

  const write = (path: string, value: unknown) => {
    mkdirSync(resolve(folder, path, '..'), { recursive: true });
    writeFileSync(join(folder, path), JSON.stringify(value));
  };

  const good = byHand();
  // Leftovers is gone, so it never heals: nothing can excuse a subject's code.
  const hollow = byHand();
  hollow.expect = [];
  (hollow.players[1].team[0] as PokemonSet).item = null;
  // Protect is still there, but nobody uses it.
  const moved = byHand();
  (moved.players[0].team[0] as PokemonSet).moves = ['dragonclaw', 'protect'];
  (moved.players[0].team[1] as PokemonSet).moves = ['rest'];
  moved.choices = moved.choices.map(choice =>
    choice.p1?.startsWith('move') ? { ...choice, p1: 'move 1 1, move 1' } : choice,
  );
  const blind = byHand();
  blind.expect = ['|-heal|p2b: '];
  const broken = byHand();
  broken.choices = [{ p1: 'team 1234', p2: 'team 1234' }, { p1: 'move 3 1, move 1' }];

  for (const [name, rewrite] of [
    ['item/good', good],
    ['item/hollow', hollow],
    ['item/moved', moved],
    ['item/blind', blind],
    ['item/broken', broken],
  ] as const) {
    write(`scenarios/${name}.json`, original());
    write(`recordings/${name}.json`, recorded(original()));
    write(`rewrites/${name}.json`, { rewrites: [rewrite], hand: { why: 'it needed a turn' } });
  }

  // Coverage finds the effects from ps-data's lists.
  for (const kind of ['abilities', 'items', 'moves']) {
    write(`data/${kind}/none.txt`, '');
  }

  write('data/items/leftovers.json', {});
  write('data/moves/protect.json', {});
  const program = resolve(import.meta.dirname, '../src/kept-code.ts');
  const builds = [{ patch: 'test', commit: showdownCommit, regulation, dir: showdown.dir }];
  execFileSync('node', [
    program,
    JSON.stringify(builds),
    join(folder, 'data'),
    folder,
    join(folder, 'rewrites'),
  ]);
  const read = (name: string) =>
    JSON.parse(readFileSync(join(folder, `rewrites/${name}.json`), 'utf8')) as {
      reason?: string;
      detail?: string;
      text?: string;
      notes?: string[];
      hand?: HandReport;
    };

  const kept = read('item/good');
  assert.deepEqual(JSON.parse(kept.text ?? ''), good, kept.detail);
  assert.deepEqual(kept.notes, []);
  const { subjects, ...rest } = kept.hand ?? ({} as HandReport);
  assert.deepEqual(subjects.names, ['item:leftovers']);
  assert.ok(subjects.blocks > 0);
  assert.deepEqual(rest, {
    why: 'it needed a turn',
    about: { removed: [], added: [] },
    expect: { removed: ['|switch|p1b: Snorlax|Snorlax, L50, M|235/235'], added: [] },
    turns: [2, 3],
  });

  const refused = read('item/hollow');
  assert.equal(refused.reason, 'the hand rewrite no longer runs all it did');
  assert.match(refused.detail ?? '', /item:leftovers onResidual/);
  const unused = read('item/moved');
  assert.equal(unused.reason, 'the hand rewrite no longer runs all it did');
  assert.match(unused.detail ?? '', /move:protect /);
  assert.equal(read('item/blind').reason, "the hand rewrite's log lacks what it expects");
  assert.equal(read('item/broken').reason, "the hand rewrite can't be recorded");
});
