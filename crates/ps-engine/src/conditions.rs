//! Conditions: effects that sit on the field, a side, a slot or a Pokémon for a while,
//! such as rain, Trick Room, Tailwind, Revival Blessing's mark on its user's slot or
//! Helping Hand's on a Pokémon, and a Pokémon's status.
//!
//! Each kind of condition is an enum with a variant per condition, named in Rust case
//! after Showdown's id (`TrickRoom` for `trickroom`), and saved under that id. A variant
//! holds the condition's own state, if it has any. Around it, an [`EffectState`] keeps
//! the two things Showdown keeps on every effect's state and the engine needs for all of
//! them: how many turns it has left, and when its state was made ([`StartOrder`]).
//!
//! A holder keeps its conditions of one kind in a [`Conditions`], in the order they
//! started. That's the order Showdown's objects keep them in, and so the order it finds
//! their handlers in, which matters wherever it sorts handlers without breaking ties, or
//! shuffles tied ones with the caller's numbers. A map sorted by name would lose it.
//!
//! The kinds are in files of their own: the field's (`field.rs`), a side's (`side.rs`), a
//! slot's (`slot.rs`), a Pokémon's (`volatile.rs`) and statuses (`status.rs`). What each
//! condition does is in the file of the move or effect that makes it, or in a file of its
//! own here if several make it, such as `weather.rs` or `choicelock.rs`. Only the
//! operations in `lifecycle.rs`, and in `state/writes/status.rs` for a status, change
//! conditions: what's here can be read anywhere but changed only there, so every change
//! is numbered, checked and traced in one place. The compiler holds this: reaching a
//! holder's list to change it takes a `Writer`, which only code here can make.
//!
//! A status is one per Pokémon and has no duration, so it isn't kept in an
//! [`EffectState`]: the Pokémon keeps its status, and its status's number apart, because
//! Showdown's number outlives the status when a Pokémon faints (`numbering.rs`).

pub(crate) mod burn;
pub(crate) mod choicelock;
pub(crate) mod commanding;
pub(crate) mod confusion;
mod copy_volatiles;
mod countdown;
mod field;
mod flinch;
mod freeze;
mod gem;
pub(crate) mod healblock;
mod lifecycle;
pub(crate) mod lockedmove;
pub(crate) mod metronome;
pub(crate) mod partiallytrapped;
mod poison;
pub(crate) mod replay;
mod side;
mod side_swap;
pub(crate) mod sleep;
mod slot;
mod stall;
mod status;
pub(crate) mod terrain;
pub(crate) mod toxic;
pub(crate) mod trapped;
mod volatile;
mod volatile_hooks;
mod volatile_ids;
mod weather;
mod weather_change;

use serde::{Deserialize, Serialize};

pub use crate::effects::FlashFire;
pub use crate::effects::Unburden;
pub use crate::moves::allyswitch::AllySwitch;
pub use crate::moves::aquaring::AquaRing;
pub use crate::moves::attract::Attract;
pub use crate::moves::banefulbunker::BanefulBunker;
pub use crate::moves::beakblast::BeakBlast;
pub use crate::moves::charge::Charge;
pub use crate::moves::chillyreception::ChillyReception;
pub use crate::moves::counter::Counter;
pub use crate::moves::curse::Curse;
pub use crate::moves::destinybond::DestinyBond;
pub use crate::moves::disable::Disable;
pub use crate::moves::dragoncheer::DragonCheer;
pub use crate::moves::electrify::Electrify;
pub use crate::moves::encore::Encore;
pub use crate::moves::endure::Endure;
pub use crate::moves::fling::Fling;
pub use crate::moves::focusenergy::FocusEnergy;
pub use crate::moves::focuspunch::FocusPunch;
pub use crate::moves::followme::{FollowMe, RagePowder};
pub use crate::moves::gastroacid::GastroAcid;
pub use crate::moves::glaiverush::GlaiveRush;
pub use crate::moves::helpinghand::HelpingHand;
pub use crate::moves::imprison::Imprison;
pub use crate::moves::ingrain::Ingrain;
pub use crate::moves::kingsshield::KingsShield;
pub use crate::moves::leechseed::LeechSeed;
pub use crate::moves::lockon::LockOn;
pub use crate::moves::magnetrise::MagnetRise;
pub use crate::moves::minimize::Minimize;
pub use crate::moves::noretreat::NoRetreat;
pub use crate::moves::octolock::Octolock;
pub use crate::moves::perishsong::PerishSong;
pub use crate::moves::powertrick::PowerTrick;
pub use crate::moves::protect::Protect;
pub use crate::moves::roost::Roost;
pub use crate::moves::saltcure::SaltCure;
pub use crate::moves::smackdown::SmackDown;
pub use crate::moves::sparklingaria::SparklingAria;
pub use crate::moves::spikyshield::SpikyShield;
pub use crate::moves::stockpile::Stockpile;
pub use crate::moves::substitute::Substitute;
pub use crate::moves::syrupbomb::SyrupBomb;
pub use crate::moves::taunt::Taunt;
pub use crate::moves::throatchop::ThroatChop;
pub use crate::moves::torment::Torment;
pub use crate::moves::uproar::Uproar;
pub use crate::moves::yawn::Yawn;
pub use crate::recharge::MustRecharge;
pub use crate::semi_invulnerable::Bounce;
pub use crate::semi_invulnerable::Dig;
pub use crate::semi_invulnerable::Dive;
pub use crate::semi_invulnerable::Fly;
pub use crate::semi_invulnerable::PhantomForce;
pub use crate::two_turn::Charging;
pub use crate::two_turn::TwoTurnMove;
pub use choicelock::ChoiceLock;
pub use commanding::Commanded;
pub use commanding::Commanding;
pub use confusion::Confusion;
pub use field::Field;
pub use field::MagicRoom;
pub use field::PseudoWeather;
pub use field::Terrain;
pub use field::Weather;
pub(crate) use field::counts_down;
pub use flinch::Flinch;
pub use gem::Gem;
pub use healblock::HealBlock;
pub(crate) use lifecycle::At;
pub use lockedmove::LockedMove;
pub use metronome::Metronome;
pub use partiallytrapped::PartiallyTrapped;
pub use replay::ConditionValue;
pub use side::AuroraVeil;
pub use side::LightScreen;
pub use side::QuickGuard;
pub use side::Reflect;
pub use side::Safeguard;
pub use side::SideCondition;
pub use side::Spikes;
pub use side::StealthRock;
pub use side::StickyWeb;
pub use side::Tailwind;
pub use side::ToxicSpikes;
pub use side::WideGuard;
pub use slot::FutureMove;
pub use slot::HealingWish;
pub use slot::RevivalBlessing;
pub use slot::SlotCondition;
pub use slot::Wish;
pub use stall::Stall;
pub(crate) use stall::works as stall_works;
pub use status::Burn;
pub use status::Freeze;
pub use status::Paralysis;
pub use status::Poison;
pub use status::Sleep;
pub use status::Status;
pub use status::Toxic;
pub use trapped::Trapped;
pub use trapped::Trapper;
pub use volatile::Volatile;

use crate::battle::Battle;
use crate::trace::Bearer;
use crate::{Effect, StepError, Visibility};

/// When an effect's state was made, among all effects' states in the battle: Showdown's
/// `effectOrder`. A lower number started earlier.
///
/// Showdown numbers the state of a condition on a side or a slot, and of a Pokémon's
/// status, volatile conditions, ability and item while it's on the field. It doesn't
/// number weather, terrain or other conditions on the whole field, nor the empty state
/// of an item a Pokémon doesn't have, which all have 0. The first number it hands out is
/// 0 too. Showdown uses the numbers to order some effects that are otherwise tied, such
/// as entry hazards as a Pokémon comes in, and Lightning Rod's redirection.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct StartOrder(u32);

impl StartOrder {
    /// Not numbered: Showdown's 0.
    pub const NONE: Self = Self(0);

    /// The number.
    #[must_use]
    pub const fn number(self) -> u32 {
        self.0
    }

    pub(crate) const fn new(number: u32) -> Self {
        Self(number)
    }
}

/// Leave to change a holder's list of conditions (`BattleState::volatiles_mut` and its
/// kin). Only code under `conditions/` can make one, so the compiler holds that only the
/// operations here change those lists.
#[derive(Clone, Copy)]
pub(crate) struct Writer(());

impl Writer {
    const fn new() -> Self {
        Self(())
    }
}

/// A condition, with what Showdown keeps on every effect's state: its `effectState`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectState<C> {
    #[serde(flatten)]
    condition: C,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duration: Option<u8>,
    order: StartOrder,
}

impl<C> EffectState<C> {
    /// The condition, with its own state.
    #[must_use]
    pub const fn condition(&self) -> &C {
        &self.condition
    }

    /// The turns it has left, counting this one, or `None` if it lasts until something
    /// ends it.
    #[must_use]
    pub const fn duration(&self) -> Option<u8> {
        self.duration
    }

    /// When its state was made.
    #[must_use]
    pub const fn order(&self) -> StartOrder {
        self.order
    }
}

/// What every kind of condition says about each of its conditions.
pub trait ConditionKind {
    /// Showdown's id for it, such as `trickroom`.
    fn id(&self) -> &'static str;

    /// The effect, as the log names it.
    fn effect(&self) -> Effect;

    /// The effect its own lines name it by as it ends: the condition's effect, except for
    /// partial trapping, which Showdown names after the move that started it
    /// (`sourceEffect`), such as `-end|p1a: Snorlax|Whirlpool|[partiallytrapped]`.
    fn shown_as(&self) -> Effect {
        self.effect()
    }
}

/// A condition's own state type, and how to find it among its kind's.
pub trait ConditionState: Sized {
    /// The kind it's one of.
    type Kind;

    /// The state, if the condition is this one.
    fn of(condition: &Self::Kind) -> Option<&Self>;
}

/// One holder's conditions of one kind, in the order they started. There's at most one
/// of each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Conditions<C>(Vec<EffectState<C>>);

impl<C> Default for Conditions<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C> Conditions<C> {
    /// None.
    pub(crate) const fn new() -> Self {
        Self(Vec::new())
    }

    /// The conditions, in the order they started.
    pub fn iter(&self) -> impl Iterator<Item = &EffectState<C>> {
        self.0.iter()
    }

    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// The state of a condition, by its state's type, if it's there.
    #[must_use]
    pub fn get<T: ConditionState<Kind = C>>(&self) -> Option<&T> {
        self.0.iter().find_map(|state| T::of(&state.condition))
    }

    /// A condition with what's kept on every state, by its state's type, if it's there.
    #[must_use]
    pub fn entry<T: ConditionState<Kind = C>>(&self) -> Option<&EffectState<C>> {
        self.0
            .iter()
            .find(|state| T::of(&state.condition).is_some())
    }
}

impl<C: ConditionKind> Conditions<C> {
    /// A condition, by Showdown's id for it, if it's there.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&EffectState<C>> {
        self.0.iter().find(|state| state.condition.id() == id)
    }

    /// Whether a condition is there, by Showdown's id for it.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.find(id).is_some()
    }

    fn find_mut(&mut self, id: &str) -> Option<&mut EffectState<C>> {
        self.0.iter_mut().find(|state| state.condition.id() == id)
    }

    /// Adds a condition after the others. The caller has checked it isn't there.
    fn push(&mut self, state: EffectState<C>) {
        debug_assert!(!self.contains(state.condition.id()), "it isn't there yet");
        self.0.push(state);
    }

    /// Takes a condition away, keeping the others in order.
    fn remove(&mut self, id: &str) -> Option<EffectState<C>> {
        let place = self.0.iter().position(|state| state.condition.id() == id)?;
        Some(self.0.remove(place))
    }
}

impl<'de, C: ConditionKind + Deserialize<'de>> Deserialize<'de> for Conditions<C> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let states = Vec::<EffectState<C>>::deserialize(deserializer)?;
        for (i, state) in states.iter().enumerate() {
            let id = state.condition.id();
            if states[..i].iter().any(|other| other.condition.id() == id) {
                return Err(serde::de::Error::custom(format!("{id} is there twice")));
            }
        }
        Ok(Self(states))
    }
}

/// What a condition does, as far as the engine has it.
pub(crate) struct ConditionHooks {
    /// Whether it may last a set number of turns: Showdown's `duration` or
    /// `durationCallback`. Starting one that may not with a number of turns is a bug, and
    /// the start operation stops it (`lifecycle.rs`).
    pub lasts: bool,
    /// When it acts at the end of the turn: Showdown's `onResidual`, `onSideResidual` or
    /// `onFieldResidual`. One that lasts a number of turns counts down then.
    pub residual: Option<ConditionResidual>,
    /// What it does when it ends, once it's gone: Showdown's `onEnd`, `onSideEnd` or
    /// `onFieldEnd`. It's given the effect the condition's lines name it by
    /// ([`ConditionKind::shown_as`]).
    pub end: Option<EndHandler>,
    /// Whether Baton Pass leaves it behind rather than passing it on: Showdown's
    /// `noCopy`. Only a Pokémon's conditions can be passed on.
    pub no_copy: bool,
    /// Who Showdown lets see it start, change and end ([`Change::visibility`]):
    /// [`Visibility::Log`] for most, and [`Visibility::Internal`] for the silent ones,
    /// which only Showdown's later checks read, such as `stall`. Silent means none of
    /// the condition's own handlers writes a line: a line the move that starts it
    /// writes doesn't count, as Bounce's `-prepare` for `bounce`, but one its handler
    /// writes does, even one marked `[silent]` such as Throat Chop's `-start`, or
    /// flinching's `cant`.
    ///
    /// [`Change::visibility`]: crate::Change::visibility
    pub visibility: Visibility,
}

/// What a condition does when it ends, called with what it was on and the effect its
/// lines name it by.
pub(crate) type EndHandler = fn(&mut Battle<'_>, Bearer, Effect);

/// A condition's handler, called with what it's on.
pub(crate) type ConditionHandler = fn(&mut Battle<'_>, Bearer) -> Result<(), StepError>;

/// When a condition acts at the end of the turn, and what it does.
#[derive(Clone, Copy)]
pub(crate) struct ConditionResidual {
    /// Showdown's order for it, or `None` for its default, which comes last.
    pub order: Option<u8>,
    /// Showdown's sub-order: its own, or the default for its kind (3 on a slot, 4 on a
    /// side, 5 on the field).
    pub sub_order: u8,
    /// What it does, once it has counted down, if it's still there; `None` if it only
    /// counts down.
    pub run: Option<ConditionHandler>,
    /// Stops the battle before it counts down, for what it would do then that isn't
    /// ported, if anything: the error, or `None` to go on.
    pub unported: Option<fn(&Battle<'_>) -> Option<StepError>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_keep_the_order_they_started_in() {
        let state = |condition, order| EffectState {
            condition,
            duration: None,
            order: StartOrder(order),
        };
        let mut field = Conditions::<PseudoWeather>::default();
        field.push(state(PseudoWeather::TrickRoom, 0));
        assert_eq!(field.len(), 1);
        assert!(field.contains("trickroom"));
        assert!(field.remove("trickroom").is_some());
        assert!(field.is_empty());
        assert!(field.remove("trickroom").is_none());
    }

    #[test]
    fn conditions_are_saved_in_order_by_showdowns_id() {
        let mut side = Conditions::<SideCondition>::default();
        side.push(EffectState {
            condition: SideCondition::Tailwind(Tailwind {}),
            duration: Some(3),
            order: StartOrder(9),
        });
        let json = serde_json::to_string(&side).unwrap();
        assert_eq!(json, r#"[{"id":"tailwind","duration":3,"order":9}]"#);
        assert_eq!(
            serde_json::from_str::<Conditions<SideCondition>>(&json).unwrap(),
            side
        );
        let twice = r#"[{"id":"tailwind","order":1},{"id":"tailwind","order":2}]"#;
        assert!(serde_json::from_str::<Conditions<SideCondition>>(twice).is_err());
    }
}
