// Says what a scenario names: the moves, abilities, items and species in its file's name, its
// `about`, its `subjects` and the log lines it expects. Those are what it's about, so
// legal-variants.ts doesn't swap them for something quieter.
//
// A Pokémon named only to say whose log line it is, as in `|-crit|p2a: Snorlax`, doesn't count:
// rewritten-text.ts writes that again if the Pokémon changes. Nor does a filler move it uses.

import { toId } from './legal-pool.ts';
import { FILLER_MOVES } from './fillers.ts';
import type { Scenario } from './scenario.ts';

/** Text as its words, in lower case, with a space at each end. */
const words = (text: string) =>
  ` ${text
    .toLowerCase()
    .replace(/[’']/g, '')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()} `;

/** What a scenario names. */
export class NamedThings {
  readonly #subjects: Set<string>;

  readonly #text: string;

  readonly #file: string;

  constructor(name: string, scenario: Scenario) {
    this.#subjects = new Set((scenario.subjects ?? []).map(s => s.slice(s.indexOf(':') + 1)));
    this.#file = words(name.slice(name.indexOf('/') + 1));
    // A Pokémon's name after its position, or in the details of one switching in.
    const expected = scenario.expect.map(text =>
      text
        // Using a filler only shows that the Pokémon moved, or when.
        .replace(
          /(\|move\|p[12][ab]?: [^|\n]*)\|([^|\n]*)/g,
          (whole, move: string, used: string) => (FILLER_MOVES.includes(toId(used)) ? move : whole),
        )
        .replace(/p[12][ab]?: [^|\n]*/g, ' ')
        .replace(/\|[^|\n]*, L50/g, ' ')
        .replace(/\|/g, ' . '),
    );
    this.#text = [scenario.about, ...expected].map(words).join('.') + this.#file;
  }

  /** Whether a move, ability or item is named. */
  has(id: string, name: string): boolean {
    return this.#subjects.has(id) || this.#text.includes(words(name));
  }

  /** Whether a species is named in the file's name, or anywhere. */
  species(name: string, where: 'file' | 'anywhere' = 'anywhere'): boolean {
    return (where === 'file' ? this.#file : this.#text).includes(words(name));
  }
}
