//! A Pokémon Champions battle engine that matches Pokémon Showdown.
//!
//! A battle is a value. [`BattleState::new`] builds one from a [`BattleSpec`],
//! and [`step`] takes a state, the players' [`Choices`] and the [`Rolls`], and
//! returns the state at the next decision. The same inputs always give the same
//! result, and the state passed in is never changed.
//!
//! **Nothing can be played yet.** A battle can be set up, which checks that
//! everything in it exists in the patch and works out stats and PP, but the first step returns
//! [`StepError::Unported`].
//!
//! ```
//! use ps_engine::{
//!     AbilityId, BattleSpec, BattleState, Choices, MoveId, NatureId, Phase, PlayerSpec,
//!     PokemonSet, RegulationId, Rolls, Seed, SpeciesId, StatsTable, StepError, step,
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
//!     moves: vec![MoveId::new("earthquake").unwrap()],
//! };
//! let player = |name: &str| PlayerSpec { name: name.into(), team: vec![garchomp.clone()] };
//!
//! let state = BattleState::new(&BattleSpec {
//!     regulation: RegulationId::new("M-D").unwrap(),
//!     patch: None,
//!     seed: Seed([0; 32]),
//!     players: [player("Red"), player("Blue")],
//! })?;
//! assert_eq!(state.phase(), Phase::NotStarted);
//!
//! let error = step(&state, &Choices::none(), Rolls::likeliest()).unwrap_err();
//! assert_eq!(error, StepError::Unported("battle start"));
//! assert_eq!(error.to_string(), "not supported yet: battle start");
//! # Ok::<(), ps_engine::SpecError>(())
//! ```

mod choice;
mod effects_with_code;
mod id;
mod log;
mod position;
mod request;
mod rolls;
mod spec;
mod state;
mod stats;
mod step;

pub use choice::{Choices, SideChoice, SlotChoice};
pub use id::{
    AbilityId, ConditionId, Effect, EffectName, ItemId, MoveId, NatureId, RegulationId, SpeciesId,
};
pub use log::{Arg, HpInfo, Line, LineKind, LogEntry, PokemonRef, Tag};
pub use position::{ParsePositionError, PokemonId, Position, SideId, Slot};
pub use ps_data::{GenderName as Gender, MoveTarget, PatchId, StatsTable, StatusId, TypeName};
pub use request::{ActiveOptions, MoveOption, PokemonInfo, Request, Requests, SideInfo};
pub use rolls::{
    BoostStat, Direction, EffectMoment, Moment, Odds, ParseRollIdError, Pick, Question, Rest,
    RollId, RollOption, RollRecord, RollTarget, RollValue, Rolls, Stage,
};
pub use spec::{BattleSpec, PlayerSpec, PokemonSet, Seed, SpecError, SpecProblem};
pub use state::{BattleResult, BattleState, MoveSlot, Phase, Pokemon, Side};
pub use step::{
    MidTurnPlan, StepError, StepOutput, SwitchReason, TurnInput, TurnOutput, legal_choices,
    run_turn, step,
};
