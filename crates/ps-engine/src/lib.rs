//! A Pokémon Champions battle engine that matches Pokémon Showdown.
//!
//! A battle is a value. [`BattleState::new`] builds one from a [`BattleSpec`],
//! and [`step`] takes a state, the players' [`Choices`] and the [`Rolls`], and
//! returns the state at the next decision. The same inputs always give the same
//! result, and the state passed in is never changed. With the state come the step's
//! log, its rolls, and a trace of what the engine did ([`TraceEvent`]), which
//! [`step_with`] can leave out. The trace says which effects' handlers ran, what
//! changed, each roll, each order that actions and handlers were put in with every tie
//! met, and each damage calculation step by step.
//!
//! **A battle can be started, and turns played in which every Pokémon uses a status move,
//! an attack or a switch, until one side has no Pokémon left.** Setting one up checks that
//! everything in it exists in the patch and works out stats and PP. The first step writes
//! the log's header and team preview, and the second takes both teams, sends out the leads
//! and asks for the first moves. Battles are singles or doubles ([`GameType`]). Each step
//! after that plays a turn: the switches, then Mega Evolutions, then the moves in order of
//! priority and Speed, then the end of the turn. If Pokémon fainted and their sides have
//! others to bring in, the step ends there, and the next takes who replaces them. Attacks
//! deal damage as Showdown works it out, with critical hits, type effectiveness and
//! accuracy, hit one Pokémon or all those next to their user, once or several times, and
//! their side effects can change stats, make the target flinch or confused, or burn,
//! paralyze or badly poison it. U-turn, Volt Switch, Flip Turn, Parting Shot and Chilly
//! Reception switch their user out: the step ends there, and the next takes who comes in
//! and plays the rest of the turn. Moves such as Roar and Dragon Tail drag in a Pokémon at
//! random. The status conditions are burn, paralysis, toxic poison and sleep, from moves
//! such as Will-O-Wisp, Thunder Wave, Spore and Rest, and abilities such as Flame Body.
//! Baton Pass passes stat stages and conditions to the Pokémon coming in. Poison and freeze
//! aren't supported yet, and few abilities, items and moves are ported. A battle stops with
//! [`StepError::Unported`], naming what it needed, when it comes to one: for an ability or
//! item, when a Pokémon holding it comes in. A step that stops gives back, in a
//! [`StoppedStep`], its log, rolls and trace as far as it got.
//!
//! ```
//! use ps_engine::{
//!     AbilityId, BattleResult, BattleSpec, BattleState, Choices, MoveId, NatureId, Phase,
//!     PlayerSpec, PokemonSet, RegulationId, Request, Rolls, SideChoice, SideId, SlotChoice,
//!     SpeciesId, StatsTable, step,
//! };
//!
//! let garchomp = PokemonSet {
//!     nickname: None,
//!     species: SpeciesId::new("garchomp").unwrap(),
//!     gender: Some(ps_engine::Gender::F),
//!     shiny: false,
//!     ability: AbilityId::new("roughskin").unwrap(),
//!     item: None,
//!     nature: NatureId::new("jolly").unwrap(),
//!     stat_points: StatsTable { hp: 2, atk: 32, def: 0, spa: 0, spd: 0, spe: 32 },
//!     moves: vec![MoveId::new("swordsdance").unwrap(), MoveId::new("earthquake").unwrap()],
//! };
//! let player = |name: &str| PlayerSpec { name: name.into(), team: vec![garchomp.clone()] };
//!
//! let state = BattleState::new(&BattleSpec {
//!     regulation: RegulationId::new("M-D").unwrap(),
//!     patch: None,
//!     game_type: ps_engine::GameType::Doubles,
//!     players: [player("Red"), player("Blue")],
//! })?;
//! assert_eq!(state.phase(), Phase::NotStarted);
//!
//! // Team preview.
//! let preview = step(&state, &Choices::none(), Rolls::likeliest())?;
//! let Phase::Awaiting(requests) = preview.state.phase() else { unreachable!() };
//! assert!(matches!(requests.p1, Request::TeamPreview { .. }));
//!
//! // Both bring their only Pokémon, and are asked for their first moves.
//! let team = || Some(SideChoice::Team(vec![0]));
//! let started = step(&preview.state, &Choices { p1: team(), p2: team() }, Rolls::likeliest())?;
//! assert_eq!(started.state.turn(), 1);
//!
//! // Both use a move, by its place in their requests.
//! let both_use = |index| {
//!     let slot = SlotChoice::Move { index, target: None, mega: false };
//!     Choices { p1: Some(SideChoice::Slots(vec![slot])), p2: Some(SideChoice::Slots(vec![slot])) }
//! };
//! // Swords Dance.
//! let turn = step(&started.state, &both_use(0), Rolls::likeliest())?;
//! assert_eq!(turn.state.turn(), 2);
//!
//! // Earthquake: the two are tied on Speed, Red's goes first by the likeliest result,
//! // and knocks out Blue's only Pokémon, so Red wins.
//! let end = step(&turn.state, &both_use(1), Rolls::likeliest())?;
//! assert_eq!(end.state.phase(), Phase::Ended(BattleResult::Win(SideId::P1)));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod accuracy;
mod ask;
mod attack;
mod attacked_by;
mod battle;
mod before_turn;
mod boosts;
mod broken_abilities;
mod changes;
mod choice;
mod conditions;
mod damage;
mod dice;
mod drag;
mod drain_and_recoil;
mod effects;
mod effects_with_code;
mod emergency_exit;
mod end_of_turn;
mod faint;
mod grounded;
mod held_items;
mod hit_immunity;
mod hit_steps;
mod id;
mod log;
mod mega;
mod modifier;
mod move_checks;
mod move_result;
mod moves;
mod multiaccuracy;
mod next_turn;
mod numbering;
mod one_hit;
mod paralysis;
mod patch_data;
mod pokemon;
mod porting;
mod position;
mod pp;
mod priority_charge;
mod recharge;
mod replacements;
mod request;
mod reveal;
mod revival;
mod rolls;
mod self_switch;
mod send_out;
mod set_status;
mod side_effects;
mod smart_target;
mod spec;
mod speed;
mod start;
mod stat_changes;
mod state;
mod stats;
mod status_guards;
mod status_move;
mod step;
mod switch_in;
mod targets;
mod team_choice;
mod trace;
mod trapping;
mod turn;
mod turn_choice;
mod two_turn;
mod type_chart;
mod use_move;

pub use boosts::Boosts;
pub use choice::{Choices, SideChoice, SlotChoice};
pub use conditions::{
    Bounce, Burn, Charge, ChillyReception, ChoiceLock, ConditionKind, ConditionState, Conditions,
    Confusion, Counter, DragonCheer, EffectState, Field, FlashFire, Flinch, FutureMove, Gem,
    HelpingHand, Imprison, Ingrain, LightScreen, MagnetRise, Metronome, MustRecharge, Paralysis,
    PartiallyTrapped, PerishSong, PhantomForce, PseudoWeather, Reflect, RevivalBlessing, Safeguard,
    SideCondition, Sleep, SlotCondition, StartOrder, Status, StealthRock, Substitute, Tailwind,
    Terrain, ThroatChop, Toxic, ToxicSpikes, Trapped, Trapper, TwoTurnMove, Volatile, Weather,
};
pub use id::{
    AbilityId, ConditionId, Effect, EffectName, ItemId, MoveId, NatureId, RegulationId, SpeciesId,
};
pub use log::{Arg, HpInfo, Line, LineKind, LogEntry, PokemonRef, Tag};
pub use pokemon::{MoveSlot, Pokemon};
pub use porting::{Porting, effects_with_code};
pub use position::{ParsePositionError, PokemonId, Position, SideId, Slot};
pub use ps_data::{GenderName as Gender, MoveTarget, PatchId, StatsTable, StatusId, TypeName};
pub use request::{ActiveOptions, Locked, MoveOption, PokemonInfo, Request, Requests, SideInfo};
pub use rolls::{
    BoostStat, Direction, EffectMoment, Moment, Odds, ParseRollIdError, Pick, Question, Rest,
    RollId, RollOption, RollRecord, RollTarget, RollValue, Rolls, Stage,
};
pub use spec::{BattleSpec, GameType, PlayerSpec, PokemonSet, SpecError, SpecProblem};
pub use state::{BattleResult, BattleState, Phase, Side};
pub use step::{
    MidTurnPlan, StepError, StepOptions, StepOutput, StoppedStep, SwitchReason, TurnInput,
    TurnOutput, Unavailable, legal_choices, run_turn, step, step_with,
};
pub use trace::{
    CalculationStep, Change, ConditionChange, DamageCalculation, Handler, Holder, OrderEntry,
    TraceEvent,
};
