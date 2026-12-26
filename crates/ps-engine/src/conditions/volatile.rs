//! Conditions on one Pokémon, which Showdown calls volatiles: they last only while it's
//! on the field, and go when it leaves.
//!
//! Showdown numbers each one's state as it starts if the Pokémon is on the field
//! ([`StartOrder`]), and keeps a Pokémon's in the order they started. Only the
//! conditions the engine plays are named here, in [`Volatile`], which ties them together. What
//! each does, and its state's struct, are in the file of the move or effect that makes it,
//! or in its own under `conditions/` if several make it.

use serde::{Deserialize, Serialize};

use super::Bounce;
use super::Charge;
use super::Charging;
use super::ChillyReception;
use super::ChoiceLock;
use super::ConditionHooks;
use super::ConditionKind;
use super::ConditionState;
use super::Confusion;
use super::Counter;
use super::Dig;
use super::Disable;
use super::Dive;
use super::DragonCheer;
use super::Endure;
use super::FlashFire;
use super::Flinch;
use super::Fling;
use super::Fly;
use super::GastroAcid;
use super::Gem;
use super::HelpingHand;
use super::Imprison;
use super::Ingrain;
use super::LockOn;
use super::MagnetRise;
use super::Metronome;
use super::MustRecharge;
use super::PartiallyTrapped;
use super::PerishSong;
use super::PhantomForce;
use super::Protect;
use super::Stall;
#[cfg(doc)]
use super::StartOrder;
use super::Substitute;
use super::Taunt;
use super::ThroatChop;
use super::Torment;
use super::Trapped;
use super::Trapper;
use super::TwoTurnMove;
use super::Unburden;
use super::choicelock;
use super::confusion;
use super::flinch;
use super::gem;
use super::metronome;
use super::partiallytrapped;
use super::stall;
use super::trapped;
use crate::effects::Hooks;
use crate::moves::charge;
use crate::moves::chillyreception;
use crate::moves::counter;
use crate::moves::disable;
use crate::moves::dragoncheer;
use crate::moves::endure;
use crate::moves::fling;
use crate::moves::gastroacid;
use crate::moves::helpinghand;
use crate::moves::imprison;
use crate::moves::ingrain;
use crate::moves::lockon;
use crate::moves::magnetrise;
use crate::moves::perishsong;
use crate::moves::protect;
use crate::moves::substitute;
use crate::moves::taunt;
use crate::moves::throatchop;
use crate::moves::torment;
use crate::{
    AbilityId, ConditionId, Effect, MoveId, effects, recharge, semi_invulnerable, two_turn,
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
    /// It's underground in the middle of Dig, and most moves miss it.
    Dig(Dig),
    /// Disable, which stops its holder using the move it used last.
    Disable(Disable),
    /// It's underwater in the middle of Dive, and most moves miss it.
    Dive(Dive),
    /// Dragon Cheer, which raises its holder's critical-hit stage.
    DragonCheer(DragonCheer),
    /// It's charging Electro Shot.
    ElectroShot(Charging),
    /// It used Endure, and can't be knocked out by a move this turn.
    Endure(Endure),
    /// Flash Fire's boost, after a Fire move hit its holder.
    FlashFire(FlashFire),
    /// It's throwing its item with Fling, which it loses once the move has hit.
    Fling(Fling),
    /// It flinched, and can't move this turn.
    Flinch(Flinch),
    /// It's in the air in the middle of Fly, and most moves miss it.
    Fly(Fly),
    /// Gastro Acid, which suppresses its holder's ability.
    GastroAcid(GastroAcid),
    /// It used up a gem, which makes its attacks stronger this turn.
    Gem(Gem),
    /// Its ally's Helping Hand, which makes its move stronger this turn.
    HelpingHand(HelpingHand),
    /// It used Imprison, which stops its foes using the moves it knows.
    Imprison(Imprison),
    /// It used Ingrain: it heals at the end of each turn, and can't switch out or be
    /// forced out.
    Ingrain(Ingrain),
    /// It used Lock-On: its next move against the Pokémon it locked on to can't miss.
    LockOn(LockOn),
    /// It used Magnet Rise, and floats off the ground.
    MagnetRise(MagnetRise),
    /// It's charging Meteor Beam.
    MeteorBeam(Charging),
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
    /// It's charging Sky Attack.
    SkyAttack(Charging),
    /// It's charging Solar Beam.
    SolarBeam(Charging),
    /// It's charging Solar Blade.
    SolarBlade(Charging),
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
    /// It has lost its item since Unburden came in, which doubles its Speed while it
    /// holds nothing.
    Unburden(Unburden),
}

impl Volatile {
    /// What it does at the moments the event runner runs (`event_runner.rs`).
    pub(crate) const fn events(&self) -> &'static Hooks {
        match self {
            Self::Bounce(_) | Self::Fly(_) => &semi_invulnerable::IN_THE_AIR_EVENTS,
            Self::Charge(_) => &charge::EVENTS,
            Self::ChillyReception(_) => &chillyreception::EVENTS,
            Self::ChoiceLock(_) => &choicelock::EVENTS,
            Self::Confusion(_) => &confusion::EVENTS,
            Self::Counter(_) => &counter::COUNTER_EVENTS,
            Self::MirrorCoat(_) => &counter::MIRROR_COAT_EVENTS,
            Self::Dig(_) => &semi_invulnerable::DIG_EVENTS,
            Self::Dive(_) => &semi_invulnerable::DIVE_EVENTS,
            Self::Disable(_) => &disable::EVENTS,
            Self::Endure(_) => &endure::EVENTS,
            Self::FlashFire(_) => &effects::FLASH_FIRE_EVENTS,
            Self::Fling(_) => &fling::EVENTS,
            Self::Flinch(_) => &flinch::EVENTS,
            Self::Gem(_) => &gem::EVENTS,
            Self::HelpingHand(_) => &helpinghand::EVENTS,
            Self::Imprison(_) => &imprison::EVENTS,
            Self::Ingrain(_) => &ingrain::EVENTS,
            Self::LockOn(_) => &lockon::EVENTS,
            Self::Metronome(_) => &metronome::EVENTS,
            Self::MustRecharge(_) => &recharge::EVENTS,
            Self::PartiallyTrapped(_) => &partiallytrapped::EVENTS,
            Self::PhantomForce(_) => &semi_invulnerable::PHANTOM_FORCE_EVENTS,
            Self::Protect(_) => &protect::EVENTS,
            Self::Substitute(_) => &substitute::EVENTS,
            Self::Taunt(_) => &taunt::EVENTS,
            Self::ThroatChop(_) => &throatchop::EVENTS,
            Self::Torment(_) => &torment::EVENTS,
            Self::Trapped(_) => &trapped::TRAPPED_EVENTS,
            Self::TwoTurnMove(_) => &two_turn::EVENTS,
            Self::Unburden(_) => &effects::UNBURDEN_EVENTS,
            _ => &Hooks::NONE,
        }
    }

    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::Bounce(_)
            | Self::Dig(_)
            | Self::Dive(_)
            | Self::Fly(_)
            | Self::PhantomForce(_) => &two_turn::MOVE_CONDITION,
            Self::ElectroShot(_)
            | Self::MeteorBeam(_)
            | Self::SkyAttack(_)
            | Self::SolarBeam(_)
            | Self::SolarBlade(_) => &two_turn::CHARGING,
            Self::Charge(_) => &charge::CONDITION,
            Self::ChillyReception(_) => &chillyreception::CONDITION,
            Self::ChoiceLock(_) => &choicelock::HOOKS,
            Self::Confusion(_) => &confusion::HOOKS,
            Self::Counter(_) | Self::MirrorCoat(_) => &counter::CONDITION,
            Self::Disable(_) => &disable::CONDITION,
            Self::DragonCheer(_) => &dragoncheer::CONDITION,
            Self::Endure(_) => &endure::CONDITION,
            Self::FlashFire(_) => &effects::FLASH_FIRE_CONDITION,
            Self::Fling(_) => &fling::CONDITION,
            Self::Flinch(_) => &flinch::HOOKS,
            Self::GastroAcid(_) => &gastroacid::CONDITION,
            Self::Gem(_) => &gem::HOOKS,
            Self::HelpingHand(_) => &helpinghand::CONDITION,
            Self::Imprison(_) => &imprison::CONDITION,
            Self::Metronome(_) => &metronome::HOOKS,
            Self::Ingrain(_) => &ingrain::CONDITION,
            Self::LockOn(_) => &lockon::CONDITION,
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
            Self::Unburden(_) => &effects::UNBURDEN_CONDITION,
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
            Self::Dig(_) => "dig",
            Self::Dive(_) => "dive",
            Self::Disable(_) => "disable",
            Self::DragonCheer(_) => "dragoncheer",
            Self::ElectroShot(_) => "electroshot",
            Self::Endure(_) => "endure",
            Self::FlashFire(_) => "flashfire",
            Self::Fling(_) => "fling",
            Self::Flinch(_) => "flinch",
            Self::Fly(_) => "fly",
            Self::GastroAcid(_) => "gastroacid",
            Self::Gem(_) => "gem",
            Self::HelpingHand(_) => "helpinghand",
            Self::Imprison(_) => "imprison",
            Self::Metronome(_) => "metronome",
            Self::MeteorBeam(_) => "meteorbeam",
            Self::Ingrain(_) => "ingrain",
            Self::LockOn(_) => "lockon",
            Self::PartiallyTrapped(_) => "partiallytrapped",
            Self::MagnetRise(_) => "magnetrise",
            Self::MirrorCoat(_) => "mirrorcoat",
            Self::MustRecharge(_) => "mustrecharge",
            Self::PerishSong(_) => "perishsong",
            Self::PhantomForce(_) => "phantomforce",
            Self::SkyAttack(_) => "skyattack",
            Self::SolarBeam(_) => "solarbeam",
            Self::SolarBlade(_) => "solarblade",
            Self::Protect(_) => "protect",
            Self::Stall(_) => "stall",
            Self::Substitute(_) => "substitute",
            Self::Taunt(_) => "taunt",
            Self::Torment(_) => "torment",
            Self::ThroatChop(_) => "throatchop",
            Self::Trapped(_) => "trapped",
            Self::Trapper(_) => "trapper",
            Self::TwoTurnMove(_) => "twoturnmove",
            Self::Unburden(_) => "unburden",
        }
    }

    fn effect(&self) -> Effect {
        match self {
            Self::FlashFire(_) | Self::Unburden(_) => {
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
            | Self::Dig(_)
            | Self::Disable(_)
            | Self::Dive(_)
            | Self::DragonCheer(_)
            | Self::ElectroShot(_)
            | Self::Endure(_)
            | Self::Fling(_)
            | Self::Fly(_)
            | Self::GastroAcid(_)
            | Self::HelpingHand(_)
            | Self::Imprison(_)
            | Self::Ingrain(_)
            | Self::LockOn(_)
            | Self::MagnetRise(_)
            | Self::MeteorBeam(_)
            | Self::MirrorCoat(_)
            | Self::PerishSong(_)
            | Self::PhantomForce(_)
            | Self::Protect(_)
            | Self::SkyAttack(_)
            | Self::SolarBeam(_)
            | Self::SolarBlade(_)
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
    Dig,
    Disable,
    Dive,
    DragonCheer,
    Endure,
    FlashFire,
    Fling,
    Flinch,
    Fly,
    GastroAcid,
    Gem,
    HelpingHand,
    Imprison,
    Ingrain,
    LockOn,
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
    Unburden,
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PokemonId, Position};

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
            Volatile::Fling(Fling {
                item: crate::ItemId::new("kingsrock").unwrap(),
            }),
            Volatile::Flinch(Flinch {}),
            Volatile::GastroAcid(GastroAcid {}),
            Volatile::Gem(Gem {}),
            Volatile::HelpingHand(HelpingHand::default()),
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
            Volatile::Dig(Dig {}),
            Volatile::Dive(Dive {}),
            Volatile::Fly(Fly {}),
            Volatile::SolarBeam(Charging {}),
            Volatile::SolarBlade(Charging {}),
            Volatile::ElectroShot(Charging {}),
            Volatile::MeteorBeam(Charging {}),
            Volatile::SkyAttack(Charging {}),
            Volatile::LockOn(LockOn {
                source: PokemonId {
                    side: crate::SideId::P2,
                    index: 1,
                },
            }),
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
