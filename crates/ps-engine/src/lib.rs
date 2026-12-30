//! A Pokémon Champions battle engine that matches Pokémon Showdown.
//!
//! A battle is a value. [`BattleState::new`] builds one from a [`BattleSpec`],
//! and [`step()`] takes a state, the players' [`Choices`] and the [`Rolls`], and
//! returns the state at the next decision. The same inputs always give the same
//! result, and the state passed in is never changed. With the state come the step's
//! log, its rolls, and a trace of what the engine did ([`TraceEvent`]), which
//! [`step_with`] can leave out. [`check_choice`] says whether one side's choice would be
//! taken, with the same checks a step makes, without playing anything. The trace says which effects' handlers ran, what
//! changed, each roll, each order that actions and handlers were put in with every tie
//! met, and each damage calculation step by step. The public types are at the crate root,
//! except the conditions' and their states, which are in [`conditions`].
//!
//! **A battle can be started, and turns played until one side has no Pokémon left.**
//! Setting one up checks that everything in it exists in the patch and works out stats
//! and PP. The first step writes the log's header and team preview, and the second takes
//! both teams, sends out the leads and asks for the first moves. Battles are singles or
//! doubles ([`GameType`]). Each step after that plays a turn: the switches, then Mega
//! Evolutions, then the moves in order of priority and Speed, then the end of the turn.
//! If Pokémon fainted and their sides have others to bring in, the step ends there, and
//! the next takes who replaces them. Attacks deal damage as Showdown works it out, with
//! critical hits, type effectiveness and accuracy, and have side effects. Status moves,
//! abilities, items and conditions change stats, status, abilities and the field. Moves
//! can switch their user out, drag a Pokémon in at random, or take effect on a later
//! turn. Not every mechanic is ported yet, and the
//! [status page](https://ps-engine-parity.pages.dev/status.html) has the counts. A battle stops
//! with [`StepError::Unported`], naming what it needed, when it comes to one: for an
//! ability or item, when a Pokémon holding it comes in. A step that stops gives back, in
//! a [`StoppedStep`], its log, rolls and trace as far as it got.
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
//!     game_type: ps_engine::GameType::Singles,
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

mod ability_change;
mod ability_end;
mod accuracy;
mod after_boost;
mod after_faint;
mod after_move;
mod after_move_secondary;
mod after_move_secondary_self;
mod after_set_status;
mod arithmetic;
mod ask;
mod attack;
mod attacked_by;
mod battle;
mod before_turn;
mod boosts;
mod both_revivals;
mod bounced_move;
mod broken_abilities;
mod called_move;
mod changes;
mod charge_turn;
mod choice;
mod choice_check;
mod chosen_switch;
pub mod conditions;
mod copied_boosts;
mod crit_raises;
mod current_ability_state;
mod curse_glitch;
mod damage;
mod dice;
mod disable_move;
mod drag;
mod drain_and_recoil;
mod effective_weather;
mod effects;
mod effects_with_code;
mod emergency_exit;
mod end_of_turn;
mod event_actions;
mod event_holders;
mod event_runner;
mod faint;
mod first_pick;
mod forme_change;
mod grounded;
mod held_items;
mod hit_damages;
mod hit_immunity;
mod hit_steps;
mod hp_loss;
mod id;
mod ignored_items;
mod illusion;
mod invulnerability;
mod item_history;
mod item_transfer;
mod last_move;
mod line_args;
mod log;
mod mega;
mod modify_boost;
mod modify_move;
mod modify_type;
mod move_aborted;
mod move_checks;
mod move_drawing;
mod move_priority;
mod move_result;
mod moves;
mod multiaccuracy;
mod next_turn;
mod numbering;
mod one_hit;
mod options;
mod paralysis;
mod patch_data;
mod per_battle_ability_state;
mod pokemon;
mod pokemon_types;
mod porting;
mod position;
mod pp;
mod prepare_hit;
mod prioritized;
mod priority_charge;
mod quashed;
mod queued_move;
mod random_target;
mod reach;
mod recharge;
mod regulation_mod;
mod replacement_choice;
mod replacements;
mod request;
mod reveal;
mod revival;
mod revival_choice;
mod roll_name;
mod rolls;
#[cfg(test)]
mod sample_battle;
mod scripted_target;
mod self_switch;
mod semi_invulnerable;
mod send_out;
mod set_status;
mod set_type;
mod side_effects;
mod single_target;
mod smart_target;
mod spec;
mod speed;
mod speed_sort;
mod spread_target;
mod start;
mod stat_changes;
mod state;
mod stats;
mod status_guards;
mod status_immunity;
mod status_move;
mod step;
mod suppressed_abilities;
mod swap_position;
mod switch_back;
mod switch_in;
mod switch_out;
mod switch_request;
mod targets;
mod team_choice;
mod terrain_change;
mod trace;
mod transform;
mod trap_pokemon;
mod trap_warning;
mod try_heal;
mod try_hit;
mod try_hit_side;
mod try_move;
mod try_primary_hit;
mod turn;
mod turn_choice;
mod turn_history;
mod two_turn;
mod type_chart;
mod use_move;
#[cfg(any(test, feature = "variant-examples"))]
pub mod variant_examples;
mod waiting_switch_in;
mod weight;

pub use attacked_by::Attacker;
pub use boosts::Boosts;
pub use choice::Choices;
pub use choice::SideChoice;
pub use choice::SlotChoice;
pub use choice_check::check_choice;
pub use copied_boosts::CopiedBoosts;
pub use copied_boosts::ItemState;
pub use current_ability_state::CurrentAbilityState;
pub use id::AbilityId;
pub use id::ConditionId;
pub use id::Effect;
pub use id::EffectName;
pub use id::ItemId;
pub use id::MoveId;
pub use id::NatureId;
pub use id::RegulationId;
pub use id::SpeciesId;
pub use item_history::ItemHistory;
pub use last_move::MoveUsed;
pub use log::Arg;
pub use log::HpInfo;
pub use log::Line;
pub use log::LineKind;
pub use log::LogEntry;
pub use log::PokemonRef;
pub use log::Tag;
pub use per_battle_ability_state::PerBattleAbilityState;
pub use pokemon::FormeLasts;
pub use pokemon::MoveSlot;
pub use pokemon::Pokemon;
pub use pokemon::Trapping;
pub use pokemon::Unseen;
pub use pokemon_types::PokemonType;
pub use pokemon_types::TypeChange;
pub use porting::Porting;
pub use porting::effects_with_code;
pub use position::ParsePositionError;
pub use position::PokemonId;
pub use position::Position;
pub use position::SideId;
pub use position::Slot;
pub use ps_data::GenderName as Gender;
pub use ps_data::MoveTarget;
pub use ps_data::PatchId;
pub use ps_data::StatsTable;
pub use ps_data::StatusId;
pub use ps_data::TypeName;
pub use request::ActiveOptions;
pub use request::Locked;
pub use request::MoveOption;
pub use request::PokemonInfo;
pub use request::Request;
pub use request::Requests;
pub use request::SideInfo;
pub use reveal::Revealed;
pub use reveal::SlotRevealed;
pub use roll_name::BoostStat;
pub use roll_name::Direction;
pub use roll_name::EffectMoment;
pub use roll_name::Moment;
pub use roll_name::ParseRollIdError;
pub use roll_name::Question;
pub use roll_name::RollId;
pub use roll_name::RollTarget;
pub use roll_name::Stage;
pub use rolls::Odds;
pub use rolls::Pick;
pub use rolls::Rest;
pub use rolls::RollOption;
pub use rolls::RollRecord;
pub use rolls::RollValue;
pub use rolls::Rolls;
pub use spec::BattleSpec;
pub use spec::GameType;
pub use spec::PlayerSpec;
pub use spec::PokemonSet;
pub use spec::SpecError;
pub use spec::SpecProblem;
pub use state::BattleResult;
pub use state::BattleState;
pub use state::Phase;
pub use state::Side;
pub use step::StepError;
pub use step::StepOptions;
pub use step::StepOutput;
pub use step::StoppedStep;
pub use step::Unavailable;
pub use step::step;
pub use step::step_with;
pub use trace::CalculationStep;
pub use trace::Change;
pub use trace::ConditionChange;
pub use trace::DamageCalculation;
pub use trace::Handler;
pub use trace::Holder;
pub use trace::OrderEntry;
pub use trace::OrderOf;
pub use trace::TraceEvent;
pub use trace::Visibility;
pub use turn_history::MoveResult;
pub use turn_history::TurnHistory;
