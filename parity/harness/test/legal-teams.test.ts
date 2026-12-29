// Tests rewriting a scenario so that both teams are legal, on the newest Showdown that's built.
//
// The scenarios are made here rather than read from `parity/scenarios`, where they're meant to
// become legal. Most are a small one with the sets scenarios used to have: Honey Gather, Nasty Plot
// on a Pokémon that can't learn it, and two of a species on a side.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';

import { findLegalTeams, isLegal } from '../src/legal-search.ts';
import type { Found } from '../src/legal-search.ts';
import { LegalPool } from '../src/legal-pool.ts';
import { NamedThings } from '../src/named-things.ts';
import { Picker } from '../src/picker.ts';
import { benchMember } from '../src/fillers.ts';
import { pointsForSpeed, speedOf } from '../src/legal-variants.ts';
import { record } from '../src/recorder.ts';
import { aboutText, expectedText, readingNotes } from '../src/rewritten-text.ts';
import type { Choices, PokemonSet, Scenario } from '../src/scenario.ts';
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
  nature: 'serious',
  stat_points: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 },
  moves,
  ...more,
});

const snorlax = () => set('snorlax', ['nastyplot']);

function scenario(
  about: string,
  red: PokemonSet[],
  blue: PokemonSet[],
  choices: Choices[],
  expect: string[],
): Scenario {
  return {
    about,
    expect,
    regulation,
    patch: null,
    seed: `sodium,${'1'.padStart(32, '0')}`,
    players: [
      { name: 'Red', team: red },
      { name: 'Blue', team: blue },
    ],
    choices,
  };
}

const recorded = (original: Scenario) => record(showdown, original, { showdown: '', scenario: '' });

const rewrite = (original: Scenario, name = 'item/a-test', seed = 0): Found =>
  findLegalTeams(showdown, pool, { name, scenario: original, recording: recorded(original) }, seed);

/** Leftovers heals a Pokémon that a move hurt, beside do-nothing Pokémon that aren't legal. */
const leftovers = () =>
  scenario(
    'Leftovers heals its holder after a hit',
    [set('garchomp', ['dragonclaw', 'swordsdance']), snorlax()],
    [set('snorlax', ['nastyplot'], { item: 'leftovers' }), snorlax()],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1 1, move 1', p2: 'move 1, move 1' },
    ],
    ['|-heal|p2a: Snorlax|', '|switch|p1b: Snorlax|Snorlax, L50, M|235/235'],
  );

test('a scenario gets legal teams, and goes the same way', () => {
  const original = leftovers();
  assert.equal(isLegal(pool, original), false);
  const found = rewrite(original);
  assert.ok('rewrites' in found, JSON.stringify(found));

  for (const made of found.rewrites) {
    assert.ok(isLegal(pool, made));
    assert.deepEqual(
      made.players.map(({ team }) => team.length),
      [6, 6],
    );
    assert.equal(made.about, original.about);
    // It still has the item it's about, where it was.
    assert.equal(made.players[1].team[0]?.item, 'leftovers');
    const log = recorded(made).steps.flatMap(step => step.log);
    assert.ok(made.expect.every(text => log.join('\n').includes(text)));
    assert.equal(made.expect.length, original.expect.length);
  }

  assert.deepEqual(rewrite(original), found);
});

test('another seed only changes who fills the teams', () => {
  const [one, two] = [0, 1].map(seed => rewrite(leftovers(), 'item/a-test', seed));
  assert.ok(one && two && 'rewrites' in one && 'rewrites' in two);
  assert.notDeepEqual(one, two);
});

test('a move nobody legal has with what it needs is left alone, and says so', () => {
  // The scenario move/roost-after-burn-up-leaves-no-type needs a Flying type with Burn Up.
  const original = scenario(
    'Roost after Burn Up leaves Talonflame with no type',
    [set('talonflame', ['burnup', 'roost'], { ability: 'galewings' }), snorlax()],
    [snorlax(), snorlax()],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1 1, move 1', p2: 'move 1, move 1' },
    ],
    ['|move|p1a: Talonflame|Burn Up|'],
  );
  const found = rewrite(original);
  assert.ok('reason' in found);
  assert.equal(found.reason, 'nobody legal has what it needs');
  assert.match(found.detail, /Talonflame.* with Burn Up, Roost/);
});

test('one item twice on a side is left alone', () => {
  const original = leftovers();
  original.players[1].team[1] = set('kangaskhan', ['nastyplot'], { item: 'leftovers' });
  const found = rewrite(original);
  assert.ok('reason' in found);
  assert.equal(found.reason, 'Item Clause');
});

test('a full team replaces a Pokémon that had nobody behind it, and it acts from then on', () => {
  const original = scenario(
    'Explosion knocks out its user',
    [set('snorlax', ['nastyplot', 'explosion']), set('machamp', ['bulkup'])],
    [snorlax(), set('garchomp', ['swordsdance'])],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 2, move 1', p2: 'move 1, move 1' },
      { p1: 'pass, move 1', p2: 'move 1, move 1' },
    ],
    ['|faint|p1a: Snorlax'],
  );
  const found = rewrite(original);
  assert.ok('rewrites' in found, JSON.stringify(found));
  const [made] = found.rewrites;
  assert.ok(made);
  assert.deepEqual(made.choices, [
    { p1: 'team 1234', p2: 'team 1234' },
    original.choices[1],
    { p1: 'switch 3, pass' },
    { p1: 'move 1, move 1', p2: 'move 1, move 1' },
  ]);
});

/** A Pokémon as the log writes it. */
const written = (name: string, maxhp: number, moves: string[]) => ({
  name,
  species: name,
  details: `${name}, L50, M`,
  maxhp,
  moves,
});

test('only what follows from another Pokémon changes in expected text', () => {
  const before = [[written('Snorlax', 235, ['Nasty Plot'])], [written('Garchomp', 183, ['Slash'])]];
  const after = [[written('Dondozo', 225, ['Curse'])], [written('Garchomp', 183, ['Slash'])]];
  const log = [
    '|switch|p1a: Dondozo|Dondozo, L50, M|225/225',
    '|move|p1a: Dondozo|Curse|p1a: Dondozo',
    '|-boost|p1a: Dondozo|def|1',
    '|move|p2a: Garchomp|Slash|p1a: Dondozo',
    '|-damage|p1a: Dondozo|200/225',
  ].join('\n');
  const rewritten = (text: string) => expectedText([text], log, before, after);
  assert.deepEqual(rewritten('|switch|p1a: Snorlax|Snorlax, L50, M|235/235'), {
    texts: ['|switch|p1a: Dondozo|Dondozo, L50, M|225/225'],
  });
  assert.deepEqual(
    rewritten(
      '|move|p1a: Snorlax|Nasty Plot|p1a: Snorlax\n|-boost|p1a: Snorlax|spa|2\n|move|p2a: Garchomp',
    ),
    {
      texts: [
        '|move|p1a: Dondozo|Curse|p1a: Dondozo\n|-boost|p1a: Dondozo|def|1\n|move|p2a: Garchomp',
      ],
    },
  );
  // Where either of two could be meant, both are expected.
  const both = [written('Snorlax', 235, []), written('Snorlax', 235, [])];
  assert.deepEqual(
    expectedText(
      ['|faint|p1a: Snorlax'],
      '|faint|p1a: Snorlax\n|faint|p1a: Dondozo',
      [both, []],
      [[written('Snorlax', 235, []), written('Dondozo', 225, [])], []],
    ),
    { texts: ['|faint|p1a: Snorlax', '|faint|p1a: Dondozo'] },
  );
  // Damage isn't written again, so this can't be met.
  const damage = '|-damage|p1a: Snorlax|200/235';
  assert.deepEqual(rewritten(damage), { missing: damage });
});

/** One side with Pokémon of these names. */
const side = (...names: string[]) => [names.map(name => written(name, 100, []))];

test('a name in the about changes with its Pokémon, unless it could mean two', () => {
  const about = 'A Snorlax hits Garchomp';
  assert.equal(
    aboutText(about, side('Snorlax', 'Garchomp'), side('Emolga', 'Garchomp')),
    'An Emolga hits Garchomp',
  );
  assert.equal(aboutText(about, side('Snorlax', 'Snorlax'), side('Snorlax', 'Emolga')), null);
  assert.equal(aboutText(about, side('Snorlax'), side('Garchomp')), null);
  assert.equal(aboutText('Two Snorlaxs', side('Snorlax'), side('Emolga')), 'Two Emolgas');
});

/** An `about` written again for a battle where the Snorlax beside Dondozo became this one. */
const becomes = (about: string, name: string) =>
  aboutText(about, side('Dondozo', 'Snorlax'), side('Dondozo', name));

/** One side with a nicknamed Pokémon of this species. */
const nicknamed = (species: string) => [[{ ...written('Rex', 100, []), species }]];

test('no Pokémon can become one the about names already', () => {
  assert.equal(becomes('Its boosts end when Dondozo faints', 'Dondozo'), null);

  // A log and the dex leave out the forme that an about can name.
  for (const [about, name] of [
    ["Mega Gengar's Shadow Tag", 'Gengar'],
    ['It turns into Palafin-Hero', 'Palafin'],
    ['Two Golisopods switch out', 'Golisopod'],
    ["Farfetch'd holds a Leek", 'Farfetch’d'],
  ] as const) {
    assert.equal(becomes(about, name), null, about);
  }

  for (const [about, name] of [
    ['Gengarite stays on its holder', 'Gengar'],
    ['Hypnosis misses', 'Hypno'],
  ] as const) {
    assert.equal(becomes(about, name), about);
  }

  // A nickname hides it in the log, but not from who reads the teams.
  assert.equal(aboutText('Garchomp hits', nicknamed('Snorlax'), nicknamed('Garchomp')), null);
});

/** The species of the Pokémon that only fill the teams, without their formes. */
function benches(found: Found): string[] {
  assert.ok('rewrites' in found, JSON.stringify(found));
  return found.rewrites.flatMap(({ players }) =>
    players.flatMap(({ team }) =>
      team.slice(2).map(({ species }) => pool.validator.dex.species.get(species).baseSpecies),
    ),
  );
}

test('the bench has no Pokémon that the about names', () => {
  const original = leftovers();
  const quiet = benches(rewrite(original));
  original.about += `, unlike Mega ${[...new Set(quiet)].join("'s, ")}`;
  const now = benches(rewrite(original));
  assert.deepEqual(
    now.filter(species => quiet.includes(species)),
    [],
  );
});

test('a rewrite that may no longer show a comparison is pointed out', () => {
  const original = leftovers();
  const changed = structuredClone(original);
  (changed.players[1].team[1] as PokemonSet).species = 'dondozo';
  assert.deepEqual(readingNotes(original, changed), []);
  original.about = 'Leftovers heals twice as much';
  changed.about = original.about;
  assert.deepEqual(readingNotes(original, changed), [
    'it may compare what happened to each snorlax (now snorlax, dondozo)',
  ]);
});

test('a move counts as named in what a scenario says, not in a line that shows it moved', () => {
  const original = leftovers();
  original.expect.push('|move|p1b: Snorlax|Nasty Plot|', '|move|p1a: Garchomp|Dragon Claw|');
  const named = new NamedThings('item/a-test', original);
  assert.equal(named.has('nastyplot', 'Nasty Plot'), false);
  assert.ok(named.has('dragonclaw', 'Dragon Claw'));
  assert.ok(named.has('leftovers', 'Leftovers'));
  assert.equal(named.species('Snorlax'), false);
  assert.ok(new NamedThings('move/snorlax-rests', original).species('Snorlax', 'file'));
});

test('Speeds are worked out as Showdown does', () => {
  const { dex } = pool.validator;

  for (const nature of ['hardy', 'sassy', 'timid']) {
    for (const spe of [0, 1, 17, 32]) {
      const slowbro = set('slowbro', ['nastyplot'], { nature });
      slowbro.stat_points.spe = spe;
      const { setup } = recorded(
        scenario('', [slowbro, snorlax()], [snorlax(), snorlax()], [], []),
      );
      assert.equal(speedOf(dex, slowbro), setup.sides[0]?.pokemon[0]?.stats.spe);
    }
  }

  const tuned = pointsForSpeed(dex, set('dondozo', []), speedOf(dex, snorlax()));
  assert.ok(tuned);
  assert.equal(speedOf(dex, { ...set('dondozo', []), ...tuned }), 50);
  assert.equal(pointsForSpeed(dex, set('dragapult', []), 50), null);
});

test('the bench is legal, and never has a species twice', () => {
  const team: PokemonSet[] = [];
  const pick = new Picker(showdown, 2, 7);

  while (team.length < 6) {
    const taken = new Set(team.map(({ species }) => pool.validator.dex.species.get(species).num));
    team.push(benchMember(pick, pool, taken));
  }

  assert.equal(pool.teamProblems(team), null);
});

test('a rewrite that no longer runs what the scenario is about is refused', t => {
  const folder = mkdtempSync(join(tmpdir(), 'kept-code-'));
  t.after(() => rmSync(folder, { recursive: true }));
  const original: Scenario = { ...leftovers(), subjects: ['item:leftovers'] };
  const found = rewrite(original);
  assert.ok('rewrites' in found);
  const [good] = found.rewrites;
  assert.ok(good);
  const hollow = structuredClone(good);
  hollow.expect = [];
  (hollow.players[1].team[0] as PokemonSet).item = null;

  const write = (path: string, value: unknown) => {
    mkdirSync(resolve(folder, path, '..'), { recursive: true });
    writeFileSync(join(folder, path), JSON.stringify(value));
  };

  for (const [name, rewrites] of [
    ['item/hollow', [hollow]],
    ['item/second', [hollow, good]],
  ] as const) {
    write(`scenarios/${name}.json`, original);
    write(`recordings/${name}.json`, recorded(original));
    write(`rewrites/${name}.json`, { rewrites });
  }

  // Coverage finds the effects from ps-data's lists.
  for (const kind of ['abilities', 'items', 'moves']) {
    write(`data/${kind}/none.txt`, '');
  }

  write('data/items/leftovers.json', {});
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
    };
  const refused = read('item/hollow');
  assert.equal(refused.reason, 'it no longer runs all it did');
  assert.match(refused.detail ?? '', /item:leftovers onResidual/);
  assert.deepEqual(JSON.parse(read('item/second').text ?? ''), good);
});
