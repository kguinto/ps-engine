// The shapes of the files the harness and the Rust side share: a scenario, which is
// everything that decides a battle; a recording, which is what Showdown did with it;
// and a trace, which is more of what Showdown did, written down for the parity
// viewer (trace.ts).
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

/**
 * What both sides choose at one decision, in Showdown's syntax. A side that isn't
 * asked to choose is left out.
 */
export interface Choices {
  p1?: string;
  p2?: string;
  /**
   * Choices Showdown refuses, tried in order before these. After the battle ends, one last
   * step can have only these.
   */
  refused?: OneSidedChoice[];
}

/** One side's choice, in Showdown's syntax, that it refuses. */
export type OneSidedChoice = { p1: string; p2?: never } | { p2: string; p1?: never };

/** A choice Showdown refused, and what it said. */
export interface Refusal {
  side: 'p1' | 'p2';
  choice: string;
  /** Showdown's own split: `invalid` can never work, `unavailable` can't right now. */
  kind: 'invalid' | 'unavailable';
  /** What Showdown told the player. Not compared: it's only for players. */
  error: string;
  /** What the player is asked afterwards, which can show what the refusal revealed. */
  request: unknown;
}

/** How many Pokémon each side has on the field at once: one or two. */
export type GameType = 'singles' | 'doubles';

/** A battle to play: everything that decides what happens in it. */
export interface Scenario {
  /** What the scenario is for. */
  about: string;
  /** The effects it's written to test, such as `item:leftovers`. Others can run in it too. */
  subjects?: string[];
  /** Text that has to be in the log, so that it's known to show what it's for. */
  expect: string[];
  /** "M-D" */
  regulation: string;
  /** Doubles if it's left out. */
  game_type?: GameType;
  /** The game patch, or null for the newest. */
  patch: string | null;
  /** The seed for Showdown's random numbers. */
  seed: string;
  players: [Player, Player];
  choices: Choices[];
}

/** The result of a named roll, in the same form as the engine's `RollValue`. */
export type RollValue =
  | { order: string[] }
  | { effect_order: [string, string][] }
  | { pick: { position: string } }
  | { number: number };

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
  /**
   * The rolls the engine makes as well, in order: how many results were possible,
   * and the number drawn.
   */
  rolls: [number, number][];
  /** Speed ties and random targets, which are given to the engine by name. */
  named: Record<string, RollValue>;
  unnamed: UnnamedTie[];
  /** The raw log, without timestamps. */
  log: string[];
  /** What each side is asked next, as Showdown sends it. */
  requests: { p1: unknown; p2: unknown };
  /** The choices refused before this step's, if the scenario has any. */
  refused?: Refusal[];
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
  /**
   * Who Illusion disguises it as: that Pokémon's place in its team as entered, from 0,
   * numbered as the side's `pokemon` are. Left out when it isn't disguised.
   */
  illusion?: number;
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
  orders: EffectOrders;
}

/** Effects by id, with the number Showdown gave each one's state as it started. */
export type Ordered = Record<string, number>;

/**
 * When each effect state in a battle was made: Showdown's `effectOrder`, from the battle's
 * one count, or 0 where Showdown doesn't number it. Laid out as {@link Snapshot} is.
 */
export interface EffectOrders {
  weather: number;
  terrain: number;
  field: Ordered;
  sides: {
    conditions: Ordered;
    slots: Ordered[];
    /** By place in the team, from 0. Null for Pokémon that weren't brought. */
    pokemon: ({ status: number; ability: number; item: number; volatiles: Ordered } | null)[];
  }[];
}

/** What an effect's handler did. Handlers that did none of these aren't kept. */
export interface EffectTrace {
  /** Such as `item:lifeorb` or `move:tailwind`: the names coverage uses. */
  effect: string;
  /** Where its holder is, such as `p1a`; `p1` for a side; null for the field. */
  holder: string | null;
  /** Showdown's event, such as `ModifyDamage`, or a callback, such as `damageCallback`. */
  event: string;
  /** The event's modifier once the handler had run, in 4096ths, if it changed it. */
  modifier: number | null;
  /** What it returned, as JSON, if that was something new. */
  returned: string | null;
  /** Whether it wrote to the log. */
  wrote: boolean;
  /** Whether it drew a number. */
  drew: boolean;
}

/** One step of a calculation: damage, speed or accuracy. */
export interface CalculationStep {
  /** Such as `base-power` or `final`. For damage, the engine uses the same names. */
  name: string;
  /** The value going in, where the step changes one. */
  from: number | null;
  /** The value coming out. Usually a number, but Showdown sometimes gives `false`. */
  to: number | boolean | null;
  /** The multiplier, in 4096ths, for steps that multiply. */
  modifier: number | null;
  /** A stat stage, or for `type`, how many times damage was doubled (negative: halved). */
  stage: number | null;
  /** Effects that changed this step. */
  effects: EffectTrace[];
}

/** One move in the order Showdown put them in. */
export interface ActionTrace {
  who: string;
  move: string;
  /** With any fraction for going first or last, such as Quick Claw's 0.1. */
  priority: number;
  speed: number;
}

/** A damage calculation. */
export interface DamageTrace {
  user: string;
  move: string;
  target: string;
  /** False or null when the move did nothing to this target. */
  result: number | boolean | null;
  crit: boolean;
  steps: CalculationStep[];
  /** Whether each step starts where the last one ended, and the last gives the result. */
  adds_up: boolean;
}

/** How a Pokémon's speed was worked out, when it changed. */
export interface SpeedTrace {
  who: string;
  /** The speed it's sorted by, which Trick Room makes negative. */
  result: number;
  steps: CalculationStep[];
  adds_up: boolean;
}

/** How a move's accuracy against one target was worked out. */
export interface AccuracyTrace {
  user: string;
  move: string;
  target: string;
  /** Out of 100, or true when it can't miss. */
  result: number | true;
  steps: CalculationStep[];
  adds_up: boolean;
}

/** A call in Showdown's code, from a stack trace. */
export interface StackFrame {
  /** The function, as V8 names it, such as `BattleActions.hitStepAccuracy`. */
  call: string;
  /** The file of Showdown's source, such as `sim/battle-actions.ts`. */
  file: string;
  line: number;
}

/** Something that happened during a step, at a position in its log. */
export type TraceEvent =
  | {
      kind: 'draw';
      at: number;
      /** What the number was for: a roll the engine makes too, or a tie or target. */
      source: 'roll' | 'tie' | 'target';
      possible: number;
      result: number;
      /** For a roll, its place in the step's rolls. */
      roll: number | null;
      /**
       * For a roll, Showdown's stack trace when it was made, as its place in the trace's
       * `stacks`.
       */
      stack: number | null;
    }
  | { kind: 'named'; at: number; id: string; value: RollValue }
  | { kind: 'unnamed'; at: number; event: string; order: string[] }
  | { kind: 'effect'; at: number; trace: EffectTrace }
  | { kind: 'order'; at: number; actions: ActionTrace[] }
  /** Placed where the calculation ended. */
  | { kind: 'damage'; at: number; trace: DamageTrace }
  | { kind: 'speed'; at: number; trace: SpeedTrace }
  /** Placed before the number drawn for it. */
  | { kind: 'accuracy'; at: number; trace: AccuracyTrace };

/** One step's events. */
export interface StepTrace {
  events: TraceEvent[];
  /** Handler calls that changed nothing, and so weren't kept. */
  quiet: number;
}

/** A recording, traced. */
export interface Trace {
  /** The Showdown commit it was traced on. */
  showdown: string;
  steps: StepTrace[];
  /**
   * Showdown's stack traces for rolls, each once, innermost frame first. Most rolls are
   * made by a few places in its code, so this keeps the trace small.
   */
  stacks: StackFrame[][];
}
