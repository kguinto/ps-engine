//! Conditions on one Pokémon, which Showdown calls volatiles: they last only while it's
//! on the field, and go when it leaves.
//!
//! Showdown numbers each one's state as it starts if the Pokémon is on the field
//! ([`StartOrder`]), and keeps a Pokémon's in the order they started. Only the
//! conditions the engine plays are here. What each does is in the file of the move or
//! effect that makes it, or in its own under `conditions/` if several make it.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{
    ConditionHooks, ConditionKind, ConditionState, choicelock, confusion, flinch, gem, metronome,
    partiallytrapped, stall, trapped,
};
use crate::effects::Hooks;
use crate::moves::{
    charge, chillyreception, counter, disable, dragoncheer, endure, helpinghand, imprison, ingrain,
    magnetrise, perishsong, protect, substitute, taunt, throatchop, torment,
};
use crate::{
    AbilityId, ConditionId, Effect, MoveId, PokemonId, Position, effects, recharge, two_turn,
};

/// A condition on a Pokémon, named as Showdown names it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
pub enum Volatile {
    /// It's in the air in the middle of Bounce, and most moves miss it.
    Bounce(Bounce),
    /// Charge, which doubles its holder's next Electric move.
    Charge(Charge),
    /// Chilly Reception's mark on its user before any move is used this turn.
    ChillyReception(ChillyReception),
    /// A Choice item's lock into the move its holder used.
    ChoiceLock(ChoiceLock),
    /// It's confused, and may hurt itself instead of moving.
    Confusion(Confusion),
    /// It chose Counter, and notes the last physical attack by a foe that hurt it this
    /// turn.
    Counter(Counter),
    /// Disable, which stops its holder using the move it used last.
    Disable(Disable),
    /// Dragon Cheer, which raises its holder's critical-hit stage.
    DragonCheer(DragonCheer),
    /// It used Endure, and can't be knocked out by a move this turn.
    Endure(Endure),
    /// Flash Fire's boost, after a Fire move hit its holder.
    FlashFire(FlashFire),
    /// It flinched, and can't move this turn.
    Flinch(Flinch),
    /// It used up a gem, which makes its attacks stronger this turn.
    Gem(Gem),
    /// Its ally's Helping Hand, which makes its move stronger this turn.
    HelpingHand(HelpingHand),
    /// It used Imprison, which stops its foes using the moves it knows.
    Imprison(Imprison),
    /// It used Ingrain: it heals at the end of each turn, and can't switch out or be
    /// forced out.
    Ingrain(Ingrain),
    /// It used Magnet Rise, and floats off the ground.
    MagnetRise(MagnetRise),
    /// Its Metronome item's count of the times it used the same move in a row.
    Metronome(Metronome),
    /// It chose Mirror Coat, and notes the last special attack by a foe that hurt it
    /// this turn.
    MirrorCoat(Counter),
    /// It has to recharge after a move such as Hyper Beam.
    MustRecharge(MustRecharge),
    /// It's held by a move such as Whirlpool: it's hurt at the end of each turn, and
    /// can't switch out while the move's user is on the field.
    PartiallyTrapped(PartiallyTrapped),
    /// Perish Song's count: its holder faints when it runs out.
    PerishSong(PerishSong),
    /// It's out of sight in the middle of Phantom Force, and every move misses it.
    PhantomForce(PhantomForce),
    /// It used Protect, and moves that Protect blocks don't reach it this turn.
    Protect(Protect),
    /// It used Protect or Endure, and using one again soon may not work.
    Stall(Stall),
    /// Its substitute, which takes hits meant for it.
    Substitute(Substitute),
    /// Taunt, which stops its holder using status moves.
    Taunt(Taunt),
    /// It was hit by Throat Chop, and can't use sound moves.
    ThroatChop(ThroatChop),
    /// Torment, which stops its holder using the same move twice in a row.
    Torment(Torment),
    /// It was trapped by a move such as Mean Look, and can't switch out while the move's
    /// user is on the field.
    Trapped(Trapped),
    /// It trapped a Pokémon with a move such as Mean Look, which goes free when it leaves
    /// the field.
    Trapper(Trapper),
    /// It's charging a move that strikes next turn, such as Bounce, and is locked into
    /// it.
    TwoTurnMove(TwoTurnMove),
}

impl Volatile {
    /// What it does at the moments the event runner runs (`event_runner.rs`).
    pub(crate) const fn events(&self) -> &'static Hooks {
        match self {
            Self::Charge(_) => &charge::EVENTS,
            Self::Endure(_) => &endure::EVENTS,
            Self::FlashFire(_) => &effects::FLASH_FIRE_EVENTS,
            Self::Gem(_) => &gem::EVENTS,
            Self::HelpingHand(_) => &helpinghand::EVENTS,
            Self::Metronome(_) => &metronome::EVENTS,
            _ => &Hooks::NONE,
        }
    }

    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::Bounce(_) | Self::PhantomForce(_) => &two_turn::MOVE_CONDITION,
            Self::Charge(_) => &charge::CONDITION,
            Self::ChillyReception(_) => &chillyreception::CONDITION,
            Self::ChoiceLock(_) => &choicelock::HOOKS,
            Self::Confusion(_) => &confusion::HOOKS,
            Self::Counter(_) | Self::MirrorCoat(_) => &counter::CONDITION,
            Self::Disable(_) => &disable::CONDITION,
            Self::DragonCheer(_) => &dragoncheer::CONDITION,
            Self::Endure(_) => &endure::CONDITION,
            Self::FlashFire(_) => &effects::FLASH_FIRE_CONDITION,
            Self::Flinch(_) => &flinch::HOOKS,
            Self::Gem(_) => &gem::HOOKS,
            Self::HelpingHand(_) => &helpinghand::CONDITION,
            Self::Imprison(_) => &imprison::CONDITION,
            Self::Metronome(_) => &metronome::HOOKS,
            Self::Ingrain(_) => &ingrain::CONDITION,
            Self::PartiallyTrapped(_) => &partiallytrapped::HOOKS,
            Self::MagnetRise(_) => &magnetrise::CONDITION,
            Self::MustRecharge(_) => &recharge::CONDITION,
            Self::PerishSong(_) => &perishsong::CONDITION,
            Self::Protect(_) => &protect::CONDITION,
            Self::Stall(_) => &stall::HOOKS,
            Self::Substitute(_) => &substitute::CONDITION,
            Self::Taunt(_) => &taunt::CONDITION,
            Self::Torment(_) => &torment::CONDITION,
            Self::ThroatChop(_) => &throatchop::CONDITION,
            Self::Trapped(_) => &trapped::TRAPPED,
            Self::Trapper(_) => &trapped::TRAPPER,
            Self::TwoTurnMove(_) => &two_turn::CONDITION,
        }
    }
}

impl ConditionKind for Volatile {
    fn id(&self) -> &'static str {
        match self {
            Self::Bounce(_) => "bounce",
            Self::Charge(_) => "charge",
            Self::ChillyReception(_) => "chillyreception",
            Self::ChoiceLock(_) => "choicelock",
            Self::Confusion(_) => "confusion",
            Self::Counter(_) => "counter",
            Self::Disable(_) => "disable",
            Self::DragonCheer(_) => "dragoncheer",
            Self::Endure(_) => "endure",
            Self::FlashFire(_) => "flashfire",
            Self::Flinch(_) => "flinch",
            Self::Gem(_) => "gem",
            Self::HelpingHand(_) => "helpinghand",
            Self::Imprison(_) => "imprison",
            Self::Metronome(_) => "metronome",
            Self::Ingrain(_) => "ingrain",
            Self::PartiallyTrapped(_) => "partiallytrapped",
            Self::MagnetRise(_) => "magnetrise",
            Self::MirrorCoat(_) => "mirrorcoat",
            Self::MustRecharge(_) => "mustrecharge",
            Self::PerishSong(_) => "perishsong",
            Self::PhantomForce(_) => "phantomforce",
            Self::Protect(_) => "protect",
            Self::Stall(_) => "stall",
            Self::Substitute(_) => "substitute",
            Self::Taunt(_) => "taunt",
            Self::Torment(_) => "torment",
            Self::ThroatChop(_) => "throatchop",
            Self::Trapped(_) => "trapped",
            Self::Trapper(_) => "trapper",
            Self::TwoTurnMove(_) => "twoturnmove",
        }
    }

    fn effect(&self) -> Effect {
        match self {
            Self::FlashFire(_) => {
                Effect::Ability(AbilityId::new(self.id()).expect("an ability's condition's id"))
            }
            Self::ChoiceLock(_)
            | Self::Confusion(_)
            | Self::Flinch(_)
            | Self::Gem(_)
            | Self::MustRecharge(_)
            | Self::PartiallyTrapped(_)
            | Self::Stall(_)
            | Self::Trapped(_)
            | Self::Trapper(_)
            | Self::TwoTurnMove(_) => {
                Effect::Condition(ConditionId::new(self.id()).expect("a shared condition's id"))
            }
            Self::Bounce(_)
            | Self::Charge(_)
            | Self::ChillyReception(_)
            | Self::Counter(_)
            | Self::Disable(_)
            | Self::DragonCheer(_)
            | Self::Endure(_)
            | Self::HelpingHand(_)
            | Self::Imprison(_)
            | Self::Ingrain(_)
            | Self::MagnetRise(_)
            | Self::MirrorCoat(_)
            | Self::PerishSong(_)
            | Self::PhantomForce(_)
            | Self::Protect(_)
            | Self::Substitute(_)
            | Self::Taunt(_)
            | Self::ThroatChop(_)
            | Self::Torment(_) => {
                Effect::Move(MoveId::new(self.id()).expect("a move's condition's id"))
            }
            // Showdown's `metronome` condition is the item's, not the move's.
            Self::Metronome(_) => Effect::Item(metronome::item()),
        }
    }

    fn shown_as(&self) -> Effect {
        match self {
            Self::PartiallyTrapped(state) => Effect::Move(state.by_move),
            _ => self.effect(),
        }
    }
}

/// The Choice lock's state: the move its holder is locked into, which Showdown keeps
/// as `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceLock {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}

/// Confusion's state: Showdown's `time`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confusion {
    /// How many more times its holder will try to move before it's over, counting the
    /// one it ends on.
    pub time: u8,
}

/// Counter's or Mirror Coat's state: what it noted of the last attack of its kind by a
/// foe that hurt its holder this turn, as Showdown's `effectState.slot` and `damage`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counter {
    /// Where the foe was, or `None` if nothing was noted yet.
    pub slot: Option<Position>,
    /// Twice the HP the attack's hit took.
    pub damage: u32,
}

/// Charge's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charge {}

/// Dragon Cheer's state: whether its holder was a Dragon type when it started, which
/// Showdown keeps as `effectState.hasDragonType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DragonCheer {
    /// It was a Dragon type, so its stage goes up by 2 rather than 1.
    pub dragon: bool,
}

/// Chilly Reception's mark's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChillyReception {}

/// Endure's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endure {}

/// Protect's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protect {}

/// The state kept for Protect and Endure used in a row: the odds against the next one
/// working, as Showdown's `effectState.counter`. It works 1 time in `counter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stall {
    /// 3 after one use, tripled with each use after, up to 729.
    pub counter: u16,
}

/// Throat Chop's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThroatChop {}

/// Flinching's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flinch {}

/// Flash Fire's boost's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlashFire {}

/// A gem's boost's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gem {}

/// Helping Hand's state: none of its own yet. Showdown keeps a multiplier, which grows
/// when it's used on the same Pokémon twice in a turn; that takes Instruct or Dancer,
/// which aren't ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpingHand {}

/// Imprison's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imprison {}

/// Metronome's count, which Showdown keeps in the condition's `effectState`: the move its
/// holder last tried to use, and how many times in a row it has used it after the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metronome {
    /// The move it last tried to use, or `None` before any: Showdown's `lastMove`.
    pub last_move: Option<MoveId>,
    /// How many times in a row it has used that move after the first:
    /// Showdown's `numConsecutive`.
    pub num_consecutive: u8,
}
/// Partial trapping's state, which Showdown keeps on its `effectState`: who trapped its
/// holder (`source`), with which move (`sourceEffect`), and what share of its holder's
/// maximum HP it takes at the end of each turn (`boundDivisor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartiallyTrapped {
    /// The Pokémon that used the move.
    pub source: PokemonId,
    /// The move, such as Whirlpool.
    #[serde(rename = "move")]
    pub by_move: MoveId,
    /// It takes 1 over this of its holder's maximum HP: 8, or 6 if the move's user held
    /// a Binding Band.
    pub divisor: u8,
}

/// The state of being trapped by a move such as Mean Look: the Pokémon that trapped it,
/// which Showdown links it to (`linkedPokemon`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trapped {
    /// The move's user.
    pub source: PokemonId,
}

/// The state of having trapped a Pokémon with a move such as Mean Look: none of its own.
/// The Pokémon it trapped each name it in theirs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trapper {}

/// Ingrain's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ingrain {}

/// Magnet Rise's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagnetRise {}

/// A substitute's state: the HP it has left, as Showdown's `effectState.hp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substitute {
    /// What it can still take.
    pub hp: u16,
}

/// Disable's state: the move it stops its holder using, which Showdown keeps as
/// `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disable {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}

/// Taunt's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taunt {}

/// Torment's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Torment {}

/// Perish Song's count's state: none of its own, as the turns left are the condition's
/// duration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerishSong {}

/// Having to recharge: it has no state of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MustRecharge {}

/// Bounce's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounce {}

/// Phantom Force's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhantomForce {}

/// The state of charging a move that strikes next turn: the move, which Showdown keeps
/// as `effectState.move`, and where it was aimed, which Showdown keeps on the move's own
/// condition as `targetLoc`. Both conditions start and end together, so keeping it here
/// comes to the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwoTurnMove {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
    /// The position it was aimed at, if one was chosen.
    pub target: Option<Position>,
}

/// Finds each condition's own state among a Pokémon's, by its type: the variant of
/// [`Volatile`] with the same name holds it.
macro_rules! states {
    ($($name:ident),* $(,)?) => {
        $(
            impl ConditionState for $name {
                type Kind = Volatile;

                fn of(condition: &Volatile) -> Option<&Self> {
                    match condition {
                        Volatile::$name(state) => Some(state),
                        _ => None,
                    }
                }
            }
        )*
    };
}

states!(
    Bounce,
    Charge,
    ChillyReception,
    ChoiceLock,
    Confusion,
    Disable,
    DragonCheer,
    Endure,
    FlashFire,
    Flinch,
    Gem,
    HelpingHand,
    Imprison,
    Ingrain,
    MagnetRise,
    Metronome,
    MustRecharge,
    PartiallyTrapped,
    PerishSong,
    PhantomForce,
    Protect,
    Stall,
    Substitute,
    Taunt,
    ThroatChop,
    Torment,
    Trapped,
    Trapper,
    TwoTurnMove,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_showdowns_and_saved_as_such() {
        let lock = MoveId::new("closecombat").unwrap();
        for volatile in [
            Volatile::Charge(Charge {}),
            Volatile::DragonCheer(DragonCheer { dragon: true }),
            Volatile::ChillyReception(ChillyReception {}),
            Volatile::ChoiceLock(ChoiceLock { move_id: lock }),
            Volatile::Confusion(Confusion { time: 3 }),
            Volatile::Counter(Counter::default()),
            Volatile::MirrorCoat(Counter {
                slot: Some(Position::new(crate::SideId::P2, crate::Slot::A)),
                damage: 152,
            }),
            Volatile::Flinch(Flinch {}),
            Volatile::Gem(Gem {}),
            Volatile::HelpingHand(HelpingHand {}),
            Volatile::Imprison(Imprison {}),
            Volatile::Metronome(Metronome::default()),
            Volatile::Ingrain(Ingrain {}),
            Volatile::MagnetRise(MagnetRise {}),
            Volatile::MustRecharge(MustRecharge {}),
            Volatile::PerishSong(PerishSong {}),
            Volatile::Endure(Endure {}),
            Volatile::Protect(Protect {}),
            Volatile::Stall(Stall { counter: 3 }),
            Volatile::Substitute(Substitute { hp: 58 }),
            Volatile::Disable(Disable { move_id: lock }),
            Volatile::Taunt(Taunt {}),
            Volatile::ThroatChop(ThroatChop {}),
            Volatile::Torment(Torment {}),
            Volatile::Bounce(Bounce {}),
            Volatile::PartiallyTrapped(PartiallyTrapped {
                source: PokemonId {
                    side: crate::SideId::P2,
                    index: 1,
                },
                by_move: MoveId::new("whirlpool").unwrap(),
                divisor: 8,
            }),
            Volatile::Trapped(Trapped {
                source: PokemonId {
                    side: crate::SideId::P2,
                    index: 0,
                },
            }),
            Volatile::Trapper(Trapper {}),
            Volatile::PhantomForce(PhantomForce {}),
            Volatile::TwoTurnMove(TwoTurnMove {
                move_id: lock,
                target: None,
            }),
        ] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], volatile.id());
            assert_eq!(volatile.effect().name().as_str(), volatile.id());
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
        let json =
            serde_json::to_value(Volatile::ChoiceLock(ChoiceLock { move_id: lock })).unwrap();
        assert_eq!(json["move"], "closecombat");
        let counted = Metronome {
            last_move: Some(lock),
            num_consecutive: 2,
        };
        let json = serde_json::to_value(Volatile::Metronome(counted)).unwrap();
        assert_eq!(json["lastMove"], "closecombat");
        assert_eq!(json["numConsecutive"], 2);
    }
}
