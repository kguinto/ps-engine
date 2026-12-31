// The parts of Showdown that the harness uses, and how to load a build of it.
//
// Showdown's build comes without types, so these are written by hand. They describe
// only what the harness touches, and can fall behind if Showdown changes. A wrong
// one shows up as a type check passing and the harness failing at run time.
//
// Loading a build turns on Node's source maps first, so that a stack trace through Showdown
// names its TypeScript, such as `sim/battle-actions.ts:804`, rather than the JavaScript built
// from it. They have to be on before the build is loaded, or Node never reads its maps. They
// change nothing else: Node only uses them to write a stack trace.

import { realpathSync } from 'node:fs';
import { createRequire, setSourceMapsSupport } from 'node:module';
import { resolve } from 'node:path';

import type { GameType, Stats } from './scenario.ts';

/** Showdown's random number generator. */
export interface Prng {
  rng: { next(): number };
  random(from?: number, to?: number): number;
  shuffle(items: unknown[], start?: number, end?: number): void;
}

/** A move, ability, item or condition. */
export interface Effect {
  id: string;
  name: string;
  effectType: string;
}

/** What an effect in play remembers. */
export interface EffectState {
  id?: string;
  target?: unknown;
  duration?: number;
  layers?: number;
  isSlotCondition?: boolean;
  /** Where the condition's source was when it started, such as `p2a`. */
  sourceSlot?: string;
  /** When the state was made, from the battle's one count, or 0 if it wasn't numbered. */
  effectOrder: number;
}

/** A Pokémon in a battle. */
export interface Pokemon {
  side: Side;
  species: { id: string };
  position: number;
  isActive: boolean;
  fainted: boolean;
  hp: number;
  maxhp: number;
  status: string;
  item: string;
  ability: string;
  statusState: EffectState;
  itemState: EffectState;
  abilityState: EffectState;
  types: string[];
  speed: number;
  storedStats: Record<string, number>;
  boosts: Record<string, number>;
  volatiles: Record<string, EffectState>;
  moveSlots: { id: string; pp: number; maxpp: number; disabled: boolean | string }[];
  set: object;
  /** Who Illusion disguises it as, or null. */
  illusion: Pokemon | null;
  getSlot(): string;
  /** Whoever is at a position given relative to this Pokémon, as an action's `targetLoc`. */
  getAtLoc(targetLoc: number): Pokemon | undefined;
  /** Whether its ability is one of these. */
  hasAbility(ability: string | string[]): boolean;
}

/** What a request offers for one Pokémon on the field. */
export interface ActiveRequest {
  moves: { move: string; id: string; target?: string; disabled?: boolean | string }[];
  canMegaEvo?: boolean;
  trapped?: boolean;
  maybeTrapped?: boolean;
}

/** What a side is asked to choose, as Showdown sends it. */
export interface Request {
  wait?: boolean;
  teamPreview?: boolean;
  maxChosenTeamSize?: number;
  forceSwitch?: boolean[];
  active?: ActiveRequest[];
  side: {
    pokemon: {
      /** Its side and name, such as `p1: Snorlax`. */
      ident: string;
      /** Its species, level and gender, such as `Snorlax, L50, M`. */
      details: string;
      condition: string;
      active: boolean;
      moves: string[];
      /** The id of the ability it started the battle with. */
      baseAbility: string;
      commanding?: boolean;
      reviving?: boolean;
    }[];
  };
}

/** One player's side of the field. */
export interface Side {
  id: 'p1' | 'p2';
  n: number;
  pokemon: Pokemon[];
  active: (Pokemon | null)[];
  sideConditions: Record<string, EffectState>;
  slotConditions: Record<string, EffectState>[];
  activeRequest: Request | null;
  choice: { error: string };
  isChoiceDone(): boolean;
}

/** An action waiting in the queue. */
export interface Action {
  choice: string;
  order: number;
  pokemon?: Pokemon;
  move?: { id: string };
  targetLoc?: number;
  /** For a move, its priority, with any fraction for going first or last. */
  priority: number;
  /** The speed it was sorted by. */
  speed: number;
}

/** A handler as Showdown sorts them. */
export interface Handler {
  effect: Effect;
  effectHolder: unknown;
  order: number | false;
  /** What the effect remembers for its holder, if anything. */
  state?: EffectState;
}

/** A move as it's being used. */
export interface ActiveMove {
  id: string;
  target: string;
  multihit?: unknown;
  forceSwitch?: boolean;
  /** Whether it's a real move, rather than a stand-in such as recharging. */
  exists: boolean;
  /** Whether it keeps its target, as Showdown's `getTarget` asks. */
  tracksTarget?: boolean;
}

type AnyFunction = (...args: never[]) => unknown;

/** A battle being played. */
export interface Battle {
  turn: number;
  /** Sends a message to the players, such as a refused choice's error. */
  send: (type: string, data: string | string[]) => void;
  midTurn: boolean;
  ended: boolean;
  winner?: string;
  log: string[];
  prng: Prng;
  sides: Side[];
  effect: Effect;
  effectState: EffectState;
  /** The move being used, if one is. */
  activeMove: ActiveMove | null;
  dex: {
    moves: { get(move: unknown): ActiveMove };
    /** Whether a type of attack can hit a Pokémon, by its types as they are now. */
    getImmunity(attack: string, target: Pokemon): boolean;
  };
  queue: { list: Action[] } & Record<string, AnyFunction>;
  actions: Record<string, AnyFunction>;
  field: {
    weather: string;
    weatherState: EffectState;
    terrain: string;
    terrainState: EffectState;
    pseudoWeather: Record<string, EffectState>;
  };
  setPlayer(side: string, options: object): void;
  choose(side: string, choice: string): boolean;
}

interface DexTable<T> {
  get(id: string): T;
  all(): T[];
}

/** A species in the dex. */
export interface Species {
  id: string;
  name: string;
  /** Its name without a forme, such as `Slowbro` for Slowbro-Galar, which is what a log calls it. */
  baseSpecies: string;
  num: number;
  gender: string;
  abilities: Record<string, string>;
  isNonstandard: string | null;
  battleOnly?: unknown;
  baseStats: Stats;
  types: string[];
}

/** An item in the dex. */
export interface Item {
  id: string;
  name: string;
  isNonstandard: string | null;
  megaStone?: Record<string, string>;
}

/** One kind of thing in Showdown's game data, by id, with its functions. */
export type DataTable = Record<string, object>;

/** Showdown's game data. */
export interface Dex {
  gen: number;
  data: Record<'Abilities' | 'Items' | 'Moves' | 'Pokedex' | 'Conditions', DataTable>;
  species: DexTable<Species> & { getMovePool(id: string): Set<string> };
  items: DexTable<Item>;
  abilities: DexTable<Effect>;
  moves: DexTable<Effect>;
  types: { names(): string[] };
  natures: DexTable<{ id: string; plus?: string; minus?: string }>;
  formats: DexTable<{ id: string; name: string; mod: string }>;
  mod(id: string): Dex;
  /** Whether a type of attack can hit a Pokémon of these types. */
  getImmunity(attack: string, types: string[]): boolean;
  /** How well it hits, as a power of two: 1 is double, -1 is half. */
  getEffectiveness(attack: string, types: string[]): number;
}

/** Checks teams against a format's rules. */
export interface Validator {
  dex: Dex;
  ruleTable: { evLimit: number | null; pickedTeamSize: number; minTeamSize: number };
  validateSet(set: object, teamHas: object): string[] | null;
  validateTeam(team: object[]): string[] | null;
}

/** What a build of Showdown exports. */
export interface Showdown {
  Battle: new (options: object) => Battle;
  PRNG: new (seed: string) => Prng;
  Dex: Dex;
  TeamValidator: { get(format: string): Validator };
  /** A name in the form of an id: `Light Clay` is `lightclay`. */
  toID(name: unknown): string;
  /**
   * Where the build is, as an absolute path with no links in it, as Node names the files it
   * loads. Not Showdown's: the harness adds it.
   */
  dir: string;
}

/** Loads a build made by `cargo xtask showdown fetch`. */
export function loadShowdown(dir: string): Showdown {
  setSourceMapsSupport(true);
  const require = createRequire(import.meta.url);
  const sim = resolve(dir, 'dist/sim');
  // Showdown's build is loaded from a path that's only known when the harness runs.
  // oxlint-disable-next-line import/no-dynamic-require
  const exported = { ...require(sim), ...require(`${sim}/team-validator`) } as object;
  return { ...exported, dir: realpathSync(dir) } as Showdown;
}

/** What each kind of format is called, in its name. */
const FORMATS = { singles: 'BSS', doubles: 'VGC' };

/** The format for a regulation, such as "M-D", if this version has it. */
export const findFormat = (
  showdown: Showdown,
  regulation: string,
  gameType: GameType = 'doubles',
) =>
  showdown.Dex.formats
    .all()
    .find(
      f =>
        f.mod === 'champions' &&
        f.name.endsWith(` Reg ${regulation}`) &&
        f.name.includes(` ${FORMATS[gameType]} `),
    );

/** The format for a regulation, which this version has to have. */
export function formatOf(showdown: Showdown, regulation: string, gameType: GameType = 'doubles') {
  const format = findFormat(showdown, regulation, gameType);

  if (!format) {
    throw new Error(
      `this version of Showdown has no ${FORMATS[gameType]} format for ${regulation}`,
    );
  }

  return format;
}
