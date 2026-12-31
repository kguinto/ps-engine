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

import { changedUses, useNotes, watchBattleUses } from '../src/battle-uses.ts';
import type { BattleUse } from '../src/battle-uses.ts';
import type { Ran } from '../src/code-blocks.ts';
import { benchMember } from '../src/fillers.ts';
import { LegalPool } from '../src/legal-pool.ts';
import { findLegalTeams, isLegal } from '../src/legal-search.ts';
import type { Found } from '../src/legal-search.ts';
import { LegalVariants, pointsForSpeed, speedOf, withinPoints } from '../src/legal-variants.ts';
import { onlyDuring, replacedFillers } from '../src/filler-stretches.ts';
import { NamedThings } from '../src/named-things.ts';
import { Picker } from '../src/picker.ts';
import { replay } from '../src/playback.ts';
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
const written = (name: string, maxhp: number, moves: string[], ability = 'Honey Gather') => ({
  name,
  species: name,
  details: `${name}, L50, M`,
  maxhp,
  moves,
  ability,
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

test('the ability a Pokémon has in place of Honey Gather is written into expected text', () => {
  const before = [
    [written('Snorlax', 235, []), written('Garchomp', 183, [])],
    [written('Venusaur', 155, ['Worry Seed'], 'Chlorophyll')],
  ];
  const after = [
    [written('Snorlax', 235, [], 'Thick Fat'), written('Garchomp', 183, [], 'Rough Skin')],
    [written('Venusaur', 155, ['Worry Seed'], 'Chlorophyll')],
  ];
  const log = [
    '|-ability|p1a: Snorlax|Insomnia|Thick Fat|[from] move: Worry Seed',
    '|-activate|p1b: Garchomp|ability: Rough Skin',
  ].join('\n');
  // Either Pokémon could have had it, so the one the log has is found.
  assert.deepEqual(
    expectedText(
      ['|-ability|p1a: Snorlax|Insomnia|Honey Gather|[from] move: Worry Seed'],
      log,
      before,
      after,
    ),
    { texts: ['|-ability|p1a: Snorlax|Insomnia|Thick Fat|[from] move: Worry Seed'] },
  );
  assert.deepEqual(
    expectedText(['|-activate|p1b: Garchomp|ability: Honey Gather'], log, before, after),
    { texts: ['|-activate|p1b: Garchomp|ability: Rough Skin'] },
  );
  // Only a whole field is an ability.
  const partly = '|-ability|p1a: Snorlax|Insomnia|Honey Gathered';
  assert.deepEqual(expectedText([partly], log, before, after), { missing: partly });
});

test('Honey Gather in expected text is replaced, not needed', () => {
  const original = scenario(
    'Worry Seed gives its target Insomnia',
    [set('venusaur', ['worryseed']), snorlax()],
    [snorlax(), snorlax()],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1 1, move 1', p2: 'move 1, move 1' },
    ],
    ['|-ability|p2a: Snorlax|Insomnia|Honey Gather|[from] move: Worry Seed'],
  );
  const found = rewrite(original);
  assert.ok('rewrites' in found, JSON.stringify(found));

  for (const made of found.rewrites) {
    const { species, ability } = made.players[1].team[0] as PokemonSet;
    const { dex } = pool.validator;
    assert.notEqual(ability, 'honeygather');
    assert.deepEqual(made.expect, [
      `|-ability|p2a: ${dex.species.get(species).name}|Insomnia|${dex.abilities.get(ability).name}|[from] move: Worry Seed`,
    ]);
  }
});

test('Stat Points over the limit come off the other stats with most first, keeping Speed', () => {
  const { dex } = pool.validator;
  const bulky = { hp: 32, atk: 0, def: 32, spa: 0, spd: 32, spe: 0 };
  assert.deepEqual(withinPoints({ ...bulky, spe: 10 }, 56), {
    hp: 18,
    atk: 0,
    def: 19,
    spa: 0,
    spd: 19,
    spe: 10,
  });
  assert.deepEqual(withinPoints(bulky, 96), bulky);
  // A stand-in that needs a Speed point has one fewer elsewhere, from HP first.
  assert.deepEqual(pointsForSpeed(dex, set('dondozo', [], { stat_points: { ...bulky } }), 50), {
    nature: 'sassy',
    stat_points: { hp: 21, atk: 0, def: 22, spa: 0, spd: 22, spe: 1 },
  });

  const original = leftovers();
  (original.players[1].team[0] as PokemonSet).stat_points = { ...bulky };
  const found = rewrite(original);
  assert.ok('rewrites' in found, JSON.stringify(found));
  const [made] = found.rewrites;
  assert.ok(made);
  assert.deepEqual(made.players[1].team[0]?.stat_points, {
    hp: 22,
    atk: 0,
    def: 22,
    spa: 0,
    spd: 22,
    spe: 0,
  });
  assert.ok(
    readingNotes(original, made).includes(
      'it had more than 66 Stat Points, so what a hit does may differ: ' +
        'snorlax: hp 32 to 22, def 32 to 22, spd 32 to 22',
    ),
  );
});

test('a species that learns no filler keeps a move of its own', () => {
  // Ditto learns only Transform.
  const original = scenario(
    'Imposter copies the foe facing Ditto',
    [set('ditto', ['nastyplot'], { ability: 'imposter', gender: 'N' }), snorlax()],
    [snorlax(), snorlax()],
    [],
    ['|-transform|p1a: Ditto|p2b: Snorlax|[from] ability: Imposter'],
  );
  const variants = new LegalVariants(pool, new NamedThings('ability/a-test', original));
  const { kept } = variants.of(original.players[0].team[0] as PokemonSet);
  assert.deepEqual(
    kept.map(({ ability, moves }) => [ability, moves]),
    [['imposter', ['transform']]],
  );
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
  // Its species is what the about names, so that's what changes.
  assert.equal(
    aboutText('A Snorlax rests', nicknamed('Snorlax'), nicknamed('Emolga')),
    'An Emolga rests',
  );
});

/** An `about` written again for a battle with one Pokémon a side. */
const rewritten = (about: string, before: [string, string], after: [string, string]) =>
  aboutText(
    about,
    before.flatMap(name => side(name)),
    after.flatMap(name => side(name)),
  );

test('no other Pokémon can become one that the about names once it is written again', () => {
  const about = 'Snorlax uses Curse';
  assert.equal(rewritten(about, ['Snorlax', 'Garchomp'], ['Emolga', 'Emolga']), null);
  assert.equal(rewritten(about, ['Snorlax', 'Emolga'], ['Emolga', 'Emolga']), null);
  assert.equal(
    rewritten('Snorlax hits Garchomp', ['Snorlax', 'Garchomp'], ['Emolga', 'Emolga']),
    null,
  );
  // It could already mean either of these.
  assert.equal(rewritten(about, ['Snorlax', 'Snorlax'], ['Emolga', 'Emolga']), 'Emolga uses Curse');
});

/** Flash Fire makes the second Flamethrower on a Snorlax stronger, as long as its filler doesn't
 * raise Special Defense. */
const twoHits = () =>
  scenario(
    "Flash Fire strengthens Arcanine's own Flamethrower",
    [set('arcanine', ['flamethrower'], { ability: 'flashfire' }), snorlax()],
    [snorlax(), set('torkoal', ['flamethrower'])],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1 1, move 1', p2: 'move 1, move 1 1' },
      { p1: 'move 1 1, move 1', p2: 'move 1, move 1 1' },
    ],
    ['|-start|p1a: Arcanine|ability: Flash Fire'],
  );

test("a filler that doesn't change what a hit uses is preferred", () => {
  const found = rewrite(twoHits());
  assert.ok('rewrites' in found, JSON.stringify(found));
  const log = recorded(found.rewrites[0] as Scenario)
    .steps.flatMap(step => step.log)
    .join('\n');
  // Everyone else sees it out of 100.
  const hp = [...log.matchAll(/\|(?:switch|-damage)\|p2a: .*?\|(\d+)\/(?!100\b)\d+/g)].map(m =>
    Number(m[1]),
  );
  assert.equal(hp.length, 3, log);
  const [full = 0, once = 0, twice = 0] = hp;
  assert.ok(once - twice > full - once, hp.join(', '));
});

test("a filler that doesn't change who could move first is preferred", () => {
  // As move/simple-beam-ends-unburden was. Dragapult moves before Hawlucha on the last turn
  // because Simple Beam ended Unburden, so a filler that raises its Speed would hide that: at +2 it
  // would move first either way, and the order would look the same.
  const original = scenario(
    'Simple Beam replaces Unburden, so its holder loses the Speed it gained from losing its item',
    [set('hawlucha', ['swordsdance'], { ability: 'unburden', item: 'leftovers' }), snorlax()],
    [set('audino', ['knockoff', 'simplebeam']), set('dragapult', ['nastyplot'])],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1, move 1', p2: 'move 1 1, move 1' },
      { p1: 'move 1, move 1', p2: 'move 2 1, move 1' },
      { p1: 'move 1, move 1', p2: 'move 2 1, move 1' },
    ],
    ['|-ability|p1a: Hawlucha|Simple|Unburden|[from] move: Simple Beam'],
  );
  const found = rewrite(original, 'move/a-test');
  assert.ok('rewrites' in found, JSON.stringify(found));
  const legal = found.rewrites[0] as Scenario;
  assert.equal(legal.players[1].team[1]?.species, 'dragapult');
  // Its Speed stage stays at 0 in every step: a move that raises or lowers it would show here.
  const log = recorded(legal)
    .steps.flatMap(step => step.log)
    .join('\n');
  assert.doesNotMatch(log, /\|-(?:un)?boost\|p2b: [^|]*\|spe\|/);
});

test('what decides who moves first is watched, once for each move or switch', () => {
  // Sableye's Prankster gives Calm Mind +1 priority. Dragapult is at +1 Speed after Dragon Dance.
  const original = scenario(
    'Prankster and Dragon Dance',
    [set('sableye', ['calmmind'], { ability: 'prankster' }), snorlax()],
    [set('dragapult', ['dragondance']), snorlax()],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1, move 1', p2: 'move 1, move 1' },
      { p1: 'move 1, move 1', p2: 'move 1, move 1' },
    ],
    [],
  );
  let uses: BattleUse[] = [];
  const different = replay(showdown, original, recorded(original), battle => {
    uses = watchBattleUses(battle, [2, 2]);
  });
  assert.equal(different, null);
  const order = (player: number) =>
    uses
      .filter(use => use.what === 'order' && use.side === player && use.member === 0)
      .map(({ used, changed }) => [used, changed]);
  assert.deepEqual(order(0), [
    ['move at priority 1, Speed 0', false],
    ['move at priority 1, Speed 0', false],
  ]);
  assert.deepEqual(order(1), [
    ['move at priority 0, Speed 0', false],
    ['move at priority 0, Speed +1', true],
  ]);
});

test("an ability that doesn't change a hit is preferred", () => {
  const original = twoHits();
  // With only physical hits, no filler for the target matters but one that raises Defense.
  (original.players[0].team[0] as PokemonSet).moves = ['firefang'];
  original.about = original.about.replace('Flamethrower', 'Fire Fang');
  const found = rewrite(original);
  assert.ok('rewrites' in found, JSON.stringify(found));
  // The quietest that Snorlax has halves the damage of Fire moves.
  assert.notEqual(found.rewrites[0]?.players[1].team[0]?.ability, 'thickfat');
});

test('a filler that gives a boost is preferred where the boost is reset', () => {
  const original = scenario(
    "A Pokémon with Curious Medicine comes in and removes its partner's stat changes",
    [snorlax(), snorlax(), set('slowkinggalar', ['nastyplot'], { ability: 'curiousmedicine' })],
    // Slower than Snorlax, so that no filler has to win a tie.
    [set('slowbro', ['nastyplot']), set('torkoal', ['irondefense'])],
    [
      { p1: 'team 123', p2: 'team 12' },
      { p1: 'move 1, move 1', p2: 'move 1, move 1' },
      { p1: 'switch 3, move 1', p2: 'move 1, move 1' },
    ],
    ['|-clearboost|p1b: Snorlax|[from] ability: Curious Medicine'],
  );
  const found = rewrite(original);
  assert.ok('rewrites' in found, JSON.stringify(found));
  const log = recorded(found.rewrites[0] as Scenario)
    .steps.flatMap(step => step.log)
    .join('\n');
  assert.match(log, /\|-boost\|p1b: [^]*\|-clearboost\|p1b: /);
});

test('a replacement keeps an immunity that the scenario sets aside', () => {
  const original = scenario(
    "Scrappy lets Sirfetch'd hit a Ghost type with Facade and Brick Break",
    [set('sirfetchd', ['facade', 'brickbreak'], { ability: 'scrappy' }), snorlax()],
    [set('gengar', ['nastyplot']), set('gengar', ['nastyplot'])],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1 1, move 1', p2: 'move 1, move 1' },
      { p1: 'move 2 2, move 1', p2: 'move 1, move 1' },
    ],
    ['|move|p1a: Sirfetch’d|Facade|p2a'],
  );
  const found = rewrite(original, 'ability/a-test');
  assert.ok('rewrites' in found, JSON.stringify(found));
  const { dex } = pool.validator;

  for (const { players } of found.rewrites) {
    for (const { species } of players[1].team.slice(0, 2)) {
      const { types } = dex.species.get(species);
      assert.ok(!dex.getImmunity('Fighting', types) && !dex.getImmunity('Normal', types), species);
    }
  }
});

/** The species of a rewrite's Pokémon that the scenario had, by side. */
const castOf = ({ players }: Scenario, original: Scenario) =>
  players.map(({ team }, i) =>
    team
      .slice(0, original.players[i]?.team.length)
      .map(({ species }) => pool.validator.dex.species.get(species).num),
  );

// Both are from scenarios that got a stand-in on each side of the same species.
for (const [name, red, blue, choices, expect, seed] of [
  [
    'Inner Focus stops its holder flinching from Fake Out, but its ally still flinches',
    [set('lucario', ['nastyplot'], { ability: 'innerfocus' }), snorlax()],
    [set('kangaskhan', ['fakeout']), set('mrmime', ['fakeout'])],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1, move 1', p2: 'move 1 1, move 1 2' },
    ],
    ['|-damage|p1a: Lucario', '|move|p1a: Lucario|Nasty Plot', '|cant|p1b: Snorlax|flinch'],
    1,
  ],
  [
    'Quick Draw lets a slow Slowbro use Shell Side Arm before a faster foe',
    [set('slowbrogalar', ['nastyplot', 'shellsidearm'], { ability: 'quickdraw' }), snorlax()],
    [set('jolteon', ['round']), snorlax()],
    [
      { p1: 'team 12', p2: 'team 12' },
      { p1: 'move 1, move 1', p2: 'move 1 2, move 1' },
      { p1: 'move 2 2, move 1', p2: 'move 1 2, move 1' },
    ],
    ['|-activate|p1a: Slowbro|ability: Quick Draw'],
    2,
  ],
] as const) {
  test(`a stand-in that the other side has too is avoided: ${name.split(' ').slice(0, 2).join(' ')}`, () => {
    const original = scenario(name, [...red], [...blue], [...choices], [...expect]);
    original.seed = `sodium,${String(seed).padStart(32, '0')}`;
    const found = rewrite(original, 'ability/a-test');
    assert.ok('rewrites' in found, JSON.stringify(found));
    const [first] = found.rewrites;
    assert.ok(first);
    const [mine, theirs] = castOf(first, original) as [number[], number[]];
    assert.deepEqual(
      mine.filter(num => theirs.includes(num)),
      [],
      JSON.stringify(first.players.map(({ team }) => team.map(({ species }) => species))),
    );
  });
}

/** A script in which only these characters ran. */
function ranAt(from: number, to: number): Ran {
  const marks = new Uint8Array(100);
  marks.fill(1, from, to);
  return new Map([['battle.js', marks]]);
}

test("engine code counts as a filler's only where nothing else ran it", () => {
  const block = { file: 'battle.js', start: 10, end: 20 };
  const ran = ranAt;
  const filler = '1 0 nastyplot';
  const fillers = new Set([filler]);
  assert.ok(
    onlyDuring(
      [
        { use: filler, ran: ran(12, 14) },
        { use: null, ran: ran(50, 60) },
      ],
      fillers,
      block,
    ),
  );
  // Run between moves too, or by another move, it's still required.
  assert.ok(
    !onlyDuring(
      [
        { use: filler, ran: ran(12, 14) },
        { use: null, ran: ran(15, 16) },
      ],
      fillers,
      block,
    ),
  );
  assert.ok(
    !onlyDuring(
      [
        { use: filler, ran: ran(12, 14) },
        { use: '0 0 surf', ran: ran(15, 16) },
      ],
      fillers,
      block,
    ),
  );
  assert.ok(!onlyDuring([{ use: filler, ran: ran(50, 60) }], fillers, block));

  // A filler that the scenario is about isn't one that was replaced.
  const original = leftovers();
  const changed = structuredClone(original);
  (changed.players[1].team[1] as PokemonSet).moves = ['amnesia'];
  assert.deepEqual([...replacedFillers(original, changed)], ['1 1 nastyplot']);
  original.subjects = ['move:nastyplot'];
  assert.deepEqual([...replacedFillers(original, changed)], []);
});

/** A use of the first side's second Pokémon. */
const use = (what: string, used: string, changed: boolean): BattleUse => ({
  side: 0,
  member: 1,
  what,
  used,
  changed,
});

/** The notes about a battle and its copy that use these. */
const notes = (before: BattleUse[], after: BattleUse[]) =>
  useNotes(changedUses(before, after), () => 'Snorlax');

test('a filler that changes what the battle uses is noted', () => {
  const plain = use('spd', '0', false);
  assert.deepEqual(notes([plain, plain], [plain, plain]), []);
  assert.deepEqual(notes([plain, plain], [plain, use('spd', '+2', true)]), [
    "a filler changes a stat that a hit uses: Snorlax's Special Defense is at +2, where it was at 0",
  ]);
  // A critical hit ignores a boost, which has to be there to be ignored.
  assert.deepEqual(notes([plain], [use('spd', '0', true)]), []);
  assert.match(
    notes([use('spd', '0', true)], [plain])[0] ?? '',
    /what was ignored|ignored is gone/,
  );
  assert.deepEqual(notes([use('changes', 'raised', true)], [use('changes', 'unchanged', false)]), [
    "a filler changes what there is to reset, copy or pass on: Snorlax's stats are unchanged, " +
      'where they were raised',
  ]);
  // A Speed stage, and a priority as Prankster gives a status move.
  const plainOrder = use('order', 'move at priority 0, Speed 0', false);
  assert.deepEqual(notes([plainOrder], [plainOrder]), []);
  assert.deepEqual(notes([plainOrder], [use('order', 'move at priority 0, Speed +2', true)]), [
    "a replacement changes what decides who moves first: Snorlax's action is " +
      'move at priority 0, Speed +2, where it was move at priority 0, Speed 0',
  ]);
  assert.deepEqual(notes([plainOrder], [use('order', 'move at priority 1, Speed 0', false)]), [
    "a replacement changes what decides who moves first: Snorlax's action is " +
      'move at priority 1, Speed 0, where it was move at priority 0, Speed 0',
  ]);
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

test('the bench has no move or ability that the scenario names, if it can', () => {
  const named = { has: (id: string) => ['nastyplot', 'swordsdance', 'overgrow'].includes(id) };

  for (let seed = 0; seed < 20; seed += 1) {
    const { ability, moves } = benchMember(new Picker(showdown, 2, seed), pool, new Set(), named);
    assert.ok(![ability, ...moves].some(id => named.has(id)), `${ability} ${moves.join(' ')}`);
  }

  // It's better to have one of them than nobody.
  assert.ok(benchMember(new Picker(showdown, 2, 0), pool, new Set(), { has: () => true }));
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

test('HP that expect pins is pointed out where the rewrite has another seed', () => {
  const original = leftovers();
  original.expect.push('|-damage|p2a: Snorlax|166/235');
  const reseeded = structuredClone(original);
  assert.deepEqual(readingNotes(original, reseeded), []);
  reseeded.seed = `sodium,${'3'.padStart(32, '0')}`;
  // Full HP doesn't come from a roll.
  assert.deepEqual(readingNotes(original, reseeded), [
    'it has another seed, so HP that its expect pins may come from another roll: ' +
      '"|-damage|p2a: Snorlax|166/235"',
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

test('a rewrite is refused if it no longer runs what the scenario is about, and noted if louder', t => {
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

  const compared = twoHits();
  const louder = structuredClone(compared);
  (louder.players[1].team[0] as PokemonSet).moves = ['amnesia'];
  (louder.players[1].team[0] as PokemonSet).ability = 'thickfat';
  // Sleep Talk raises nothing, so it doesn't run the engine's code for raising stats that Nasty
  // Plot did. That code went with the filler it was replaced with.
  const quiet = structuredClone(compared);

  for (const [player, member] of [
    [0, 1],
    [1, 0],
  ] as const) {
    (quiet.players[player].team[member] as PokemonSet).moves = ['sleeptalk'];
  }

  for (const [name, before, rewrites] of [
    ['item/hollow', original, [hollow]],
    ['item/second', original, [hollow, good]],
    ['item/louder', compared, [louder]],
    ['item/quiet', compared, [quiet, louder]],
  ] as const) {
    write(`scenarios/${name}.json`, before);
    write(`recordings/${name}.json`, recorded(before));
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
      notes?: string[];
    };
  const refused = read('item/hollow');
  assert.equal(refused.reason, 'it no longer runs all it did');
  assert.match(refused.detail ?? '', /item:leftovers onResidual/);
  assert.deepEqual(JSON.parse(read('item/second').text ?? ''), good);
  // There's nothing better to choose, so it's chosen, with notes.
  const said = read('item/louder').notes?.join('\n') ?? '';
  assert.match(said, /Special Defense is at \+2/);
  assert.match(said, /thickfat/i);
  const quieter = read('item/quiet');
  assert.deepEqual(JSON.parse(quieter.text ?? ''), quiet, quieter.detail);
  assert.deepEqual(quieter.notes, []);
});
