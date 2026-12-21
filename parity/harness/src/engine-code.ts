// Lists the code of Showdown's battle engine, so that coverage can say what no scenario runs.
//
// That's every method of the six classes a battle is made of, such as `Battle` and
// `Pokemon`, and the handlers of the rules in the format. Where Champions replaces a method,
// in its `scripts.ts`, only the replacement is listed, since the original never runs.
//
// It has the same shape as an effect's functions (effects.ts), with a class in place of the
// effect: `engine:pokemon` and `ignoringItem`. The rules are together under `engine:rules`,
// such as `teampreview.onTeamPreview`. Checking teams isn't part of a battle, so handlers
// that only do that aren't listed.

import type { Callback } from './effects.ts';
import { formatOf } from './showdown.ts';
import type { Dex, Showdown } from './showdown.ts';

/** What an engine class's name starts with, where effects have their kind. */
export const ENGINE = 'engine:';

/** The parts of a battle that lead to its classes and rules. */
interface Parts {
  dex: Dex & { formats: { get(id: string): object } };
  ruleTable: Map<string, unknown>;
  actions: object;
  queue: object;
  field: object;
  sides: { pokemon: object[] }[];
}

type Table = Record<string, unknown>;

/** A rule's handlers that only check or change teams, before there's a battle. */
const FOR_TEAMS = /^on(Validate|Change)/;

/** The methods of an object's class, getters included, with those that `scripts` replaces. */
function methodsOf(part: string, object: object, scripts: Table): Callback[] {
  const prototype = Object.getPrototypeOf(object) as object;
  const methods = Object.entries(Object.getOwnPropertyDescriptors(prototype)).flatMap(
    ([name, property]) => {
      const { value, get } = property as { value?: unknown; get?: () => unknown };
      // Own properties only: every object inherits a `constructor` and `toString`.
      const run: unknown = Object.hasOwn(scripts, name) ? scripts[name] : (value ?? get);
      return typeof run === 'function' ? [{ effect: `${ENGINE}${part}`, name, run }] : [];
    },
  );
  const known = new Set(methods.map(({ name }) => name));
  const added = Object.entries(scripts).flatMap(([name, run]) =>
    typeof run === 'function' && !known.has(name)
      ? [{ effect: `${ENGINE}${part}`, name, run }]
      : [],
  );
  return [...methods, ...added];
}

/** Every method of the battle engine, and every handler of a regulation's rules. */
export function engineCallbacks(showdown: Showdown, regulation: string): Callback[] {
  const battle = new showdown.Battle({ formatid: formatOf(showdown, regulation).id });
  // The classes of a side and a Pokémon are only reached from one. The team isn't checked.
  const team = [{ species: 'snorlax', ability: 'immunity', moves: ['rest'], level: 50, evs: {} }];
  battle.setPlayer('p1', { name: 'Red', team });
  const { dex, ruleTable, actions, queue, field, sides } = battle as unknown as Parts;
  const [side] = sides as [Parts['sides'][number]];
  const scripts = (dex.data as unknown as Record<string, Table>)['Scripts'] as Table;
  const parts: [string, object, unknown][] = [
    ['battle', battle, scripts],
    ['actions', actions, scripts['actions']],
    ['queue', queue, scripts['queue']],
    ['field', field, scripts['field']],
    ['side', side, scripts['side']],
    ['pokemon', side.pokemon[0] as object, scripts['pokemon']],
  ];
  const rules = [...ruleTable.keys()]
    // The rest are bans and unbans, such as `-mythical`.
    .filter(rule => /^[a-z]/.test(rule))
    .toSorted()
    .flatMap(rule =>
      Object.entries(dex.formats.get(rule)).flatMap(([name, run]: [string, unknown]) =>
        typeof run === 'function' && !FOR_TEAMS.test(name)
          ? [{ effect: `${ENGINE}rules`, name: `${rule}.${name}`, run }]
          : [],
      ),
    );

  return [
    ...parts.flatMap(([part, object, replaced]) =>
      methodsOf(part, object, (replaced ?? {}) as Table),
    ),
    ...rules,
  ];
}
