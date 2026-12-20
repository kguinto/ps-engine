// The shapes of the files the harness and the Rust side share: a scenario, which is
// everything that decides a battle, and a recording, which is what Showdown did
// with it.
//
// The Rust side reads these as JSON, so a change here needs a matching change
// there. Fields that mirror the engine's own types, such as `stat_points`, keep the
// engine's names.

/** A number for each stat. */
export interface Stats {
  hp: number;
  atk: number;
  def: number;
  spa: number;
  spd: number;
  spe: number;
}

/** A Pokémon, in the same form as the engine's `PokemonSet`. */
export interface PokemonSet {
  nickname: string | null;
  species: string;
  gender: 'M' | 'F' | 'N';
  shiny: boolean;
  ability: string;
  item: string | null;
  nature: string;
  stat_points: Stats;
  moves: string[];
}

/** One side of a battle. */
export interface Player {
  name: string;
  team: PokemonSet[];
}

/** What both sides choose at one decision, in Showdown's syntax. A side that isn't
 * asked to choose is left out. */
export interface Choices {
  p1?: string;
  p2?: string;
}

/** A battle to play: everything that decides what happens in it. */
export interface Scenario {
  /** What the scenario is for. */
  about: string;
  /** Text that has to be in the log, so that it's known to show what it's for. */
  expect: string[];
  /** "M-D" */
  regulation: string;
  /** The game patch, or null for the newest. */
  patch: string | null;
  /** The seed for Showdown's random numbers. */
  seed: string;
  players: [Player, Player];
  choices: Choices[];
}

/** The result of a named roll, in the same form as the engine's `RollValue`. */
export type RollValue =
  { order: string[] } | { effect_order: [string, string][] } | { pick: { position: string } };

/** A tie that the engine's roll names don't cover. */
export interface UnnamedTie {
  /** The event being run. */
  event: string;
  /** What was tied, in the order Showdown settled on. */
  order: string[];
}

/** What happened at one decision: what was chosen, and everything that followed. */
export interface Step {
  choices: Choices;
  /** Every number drawn, for replaying the step on Showdown. */
  numbers: number[];
  /** The rolls the engine makes as well, in order: how many results were possible,
   * and the number drawn. */
  rolls: [number, number][];
  /** Speed ties and random targets, which are given to the engine by name. */
  named: Record<string, RollValue>;
  unnamed: UnnamedTie[];
  /** The raw log, without timestamps. */
  log: string[];
  /** What each side is asked next, as Showdown sends it. */
  requests: { p1: unknown; p2: unknown };
  state: Snapshot;
}

/** A scenario as Showdown played it. */
export interface Recording {
  /** The Showdown commit it was made with. */
  showdown: string;
  /** SHA-256 of the scenario. */
  scenario: string;
  /** The battle before anything has happened. */
  setup: Snapshot;
  steps: Step[];
  /** The winning player's name, "" for a tie, or null if the battle isn't over. */
  winner: string | null;
}

/** An effect and how long it has left, or null if it doesn't run out. */
export type Timed = Record<string, number | null>;

/** The parts of a Pokémon's state that are compared. */
export interface PokemonSnapshot {
  species: string;
  /** "p1a", or null when it isn't on the field. */
  position: string | null;
  hp: number;
  maxhp: number;
  status: string | null;
  item: string | null;
  ability: string;
  types: string[];
  stats: Record<string, number>;
  /** Only stats that have changed. */
  boosts: Record<string, number>;
  /** The speed Showdown last recorded for it, which decides the order of effects. */
  speed: number;
  volatiles: Timed;
  /** Each move's id, PP and maximum PP. */
  moves: [string, number, number][];
}

/** The parts of a battle's state that are compared. */
export interface Snapshot {
  turn: number;
  weather: Timed;
  terrain: Timed;
  field: Timed;
  sides: {
    /** With the number of layers, for hazards. */
    conditions: Record<string, { duration: number | null; layers: number | null }>;
    slots: Timed[];
    /** By place in the team, from 0. Null for Pokémon that weren't brought. */
    pokemon: (PokemonSnapshot | null)[];
  }[];
}
