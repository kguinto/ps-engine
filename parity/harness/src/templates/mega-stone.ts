// A scenario for each Mega Stone in ps-data. A stone's only code in Showdown decides whether
// it can be taken, and it can't be from the Pokémon it's for. So Knock Off hits the holder,
// and next turn it Mega Evolves, which it can only do if it still has the stone.

import type { PokemonSet, Scenario } from '../scenario.ts';
import type { Item, Showdown } from '../showdown.ts';

const set = (species: string, ability: string, moves: string[]): PokemonSet => ({
  nickname: null,
  species,
  gender: 'M',
  shiny: false,
  ability,
  item: null,
  nature: 'serious',
  stat_points: { hp: 0, atk: 0, def: 0, spa: 0, spd: 0, spe: 0 },
  moves,
});

/**
 * The scenarios, by file name.
 *
 * @param items - every item in ps-data; the ones that aren't stones are skipped
 */
export function megaStoneScenarios(
  showdown: Showdown,
  regulation: string,
  items: Item[],
): Map<string, Scenario> {
  const { species } = showdown.Dex.mod('champions');
  const scenarios = new Map<string, Scenario>();

  for (const { id, name, megaStone } of items) {
    // A stone for several formes works the same for each, so the first will do.
    const [holder] = Object.keys(megaStone ?? {});

    if (holder) {
      const { id: speciesId, gender, abilities, baseSpecies } = species.get(holder);
      const ability = (abilities['0'] as string).toLowerCase().replace(/[^a-z0-9]+/g, '');
      scenarios.set(`${id}-cannot-be-knocked-off`, {
        about: `Knock Off can't take ${name} from ${holder}, which then Mega Evolves`,
        subjects: [`item:${id}`],
        expect: ['|move|p2a: Pikachu|Knock Off|p1a', `|-mega|p1a: ${baseSpecies}|`],
        regulation,
        patch: null,
        seed: 'sodium,00000000000000000000000000000001',
        players: [
          {
            name: 'Red',
            team: [
              {
                ...set(speciesId, ability, ['nastyplot']),
                gender: (gender || 'M') as PokemonSet['gender'],
                item: id,
              },
              set('snorlax', 'immunity', ['nastyplot']),
            ],
          },
          {
            name: 'Blue',
            // Pikachu is weak enough not to knock the holder out.
            team: [
              set('pikachu', 'static', ['knockoff', 'nastyplot']),
              set('snorlax', 'immunity', ['nastyplot']),
            ],
          },
        ],
        choices: [
          { p1: 'team 12', p2: 'team 12' },
          { p1: 'move 1, move 1', p2: 'move 1 1, move 1' },
          { p1: 'move 1 mega, move 1', p2: 'move 2, move 1' },
        ],
      });
    }
  }

  return scenarios;
}
