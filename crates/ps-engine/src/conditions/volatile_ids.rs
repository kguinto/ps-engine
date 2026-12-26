//! What identifies each condition on a Pokémon ([`Volatile`]): Showdown's id for it and
//! the effect the log names it by ([`ConditionKind`]), and which variant holds each
//! condition's own state type ([`ConditionState`]), so a Pokémon's list can be searched
//! by type. A new condition adds a line to each.

use super::{
    AllySwitch, Attract, BanefulBunker, Bounce, Charge, ChillyReception, ChoiceLock, Confusion,
    Curse, DestinyBond, Dig, Disable, Dive, DragonCheer, Encore, Endure, FlashFire, Flinch, Fling,
    Fly, FocusEnergy, FollowMe, GastroAcid, Gem, HelpingHand, Imprison, Ingrain, KingsShield,
    LeechSeed, LockOn, LockedMove, MagnetRise, Metronome, MustRecharge, PartiallyTrapped,
    PerishSong, PhantomForce, Protect, RagePowder, Roost, SmackDown, SpikyShield, Stall, Stockpile,
    Substitute, Taunt, ThroatChop, Torment, Trapped, Trapper, TwoTurnMove, Unburden, Uproar, Yawn,
    metronome,
};
use super::{ConditionKind, ConditionState, Volatile};
use crate::{AbilityId, ConditionId, Effect, MoveId};

impl ConditionKind for Volatile {
    fn id(&self) -> &'static str {
        match self {
            Self::AllySwitch(_) => "allyswitch",
            Self::Attract(_) => "attract",
            Self::BanefulBunker(_) => "banefulbunker",
            Self::Bounce(_) => "bounce",
            Self::Charge(_) => "charge",
            Self::ChillyReception(_) => "chillyreception",
            Self::ChoiceLock(_) => "choicelock",
            Self::Confusion(_) => "confusion",
            Self::Counter(_) => "counter",
            Self::Curse(_) => "curse",
            Self::DestinyBond(_) => "destinybond",
            Self::Dig(_) => "dig",
            Self::Dive(_) => "dive",
            Self::Disable(_) => "disable",
            Self::DragonCheer(_) => "dragoncheer",
            Self::ElectroShot(_) => "electroshot",
            Self::Encore(_) => "encore",
            Self::Endure(_) => "endure",
            Self::FlashFire(_) => "flashfire",
            Self::Fling(_) => "fling",
            Self::Flinch(_) => "flinch",
            Self::Fly(_) => "fly",
            Self::FocusEnergy(_) => "focusenergy",
            Self::FollowMe(_) => "followme",
            Self::GastroAcid(_) => "gastroacid",
            Self::Gem(_) => "gem",
            Self::HelpingHand(_) => "helpinghand",
            Self::Imprison(_) => "imprison",
            Self::Metronome(_) => "metronome",
            Self::MeteorBeam(_) => "meteorbeam",
            Self::Ingrain(_) => "ingrain",
            Self::KingsShield(_) => "kingsshield",
            Self::LeechSeed(_) => "leechseed",
            Self::LockOn(_) => "lockon",
            Self::LockedMove(_) => "lockedmove",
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
            Self::RagePowder(_) => "ragepowder",
            Self::Roost(_) => "roost",
            Self::SmackDown(_) => "smackdown",
            Self::SpikyShield(_) => "spikyshield",
            Self::Stall(_) => "stall",
            Self::Stockpile(_) => "stockpile",
            Self::Substitute(_) => "substitute",
            Self::Taunt(_) => "taunt",
            Self::Torment(_) => "torment",
            Self::ThroatChop(_) => "throatchop",
            Self::Trapped(_) => "trapped",
            Self::Trapper(_) => "trapper",
            Self::TwoTurnMove(_) => "twoturnmove",
            Self::Unburden(_) => "unburden",
            Self::Uproar(_) => "uproar",
            Self::Yawn(_) => "yawn",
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
            | Self::LockedMove(_)
            | Self::MustRecharge(_)
            | Self::PartiallyTrapped(_)
            | Self::Stall(_)
            | Self::Trapped(_)
            | Self::Trapper(_)
            | Self::TwoTurnMove(_) => {
                Effect::Condition(ConditionId::new(self.id()).expect("a shared condition's id"))
            }
            Self::AllySwitch(_)
            | Self::Attract(_)
            | Self::BanefulBunker(_)
            | Self::Bounce(_)
            | Self::Charge(_)
            | Self::ChillyReception(_)
            | Self::Counter(_)
            | Self::Curse(_)
            | Self::DestinyBond(_)
            | Self::Dig(_)
            | Self::Disable(_)
            | Self::Dive(_)
            | Self::DragonCheer(_)
            | Self::ElectroShot(_)
            | Self::Encore(_)
            | Self::Endure(_)
            | Self::Fling(_)
            | Self::Fly(_)
            | Self::FocusEnergy(_)
            | Self::FollowMe(_)
            | Self::GastroAcid(_)
            | Self::HelpingHand(_)
            | Self::Imprison(_)
            | Self::Ingrain(_)
            | Self::KingsShield(_)
            | Self::LeechSeed(_)
            | Self::LockOn(_)
            | Self::MagnetRise(_)
            | Self::MeteorBeam(_)
            | Self::MirrorCoat(_)
            | Self::PerishSong(_)
            | Self::PhantomForce(_)
            | Self::Protect(_)
            | Self::RagePowder(_)
            | Self::Roost(_)
            | Self::SpikyShield(_)
            | Self::SkyAttack(_)
            | Self::SmackDown(_)
            | Self::SolarBeam(_)
            | Self::SolarBlade(_)
            | Self::Stockpile(_)
            | Self::Substitute(_)
            | Self::Taunt(_)
            | Self::ThroatChop(_)
            | Self::Torment(_)
            | Self::Uproar(_)
            | Self::Yawn(_) => {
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
    AllySwitch,
    Attract,
    BanefulBunker,
    Curse,
    DestinyBond,
    LeechSeed,
    Stockpile,
    Yawn,
    Bounce,
    Charge,
    ChillyReception,
    ChoiceLock,
    Confusion,
    Dig,
    Disable,
    Dive,
    DragonCheer,
    Encore,
    Endure,
    FlashFire,
    Fling,
    Flinch,
    Fly,
    FocusEnergy,
    FollowMe,
    GastroAcid,
    Gem,
    HelpingHand,
    Imprison,
    Ingrain,
    KingsShield,
    LockOn,
    LockedMove,
    MagnetRise,
    Metronome,
    MustRecharge,
    PartiallyTrapped,
    PerishSong,
    PhantomForce,
    Protect,
    RagePowder,
    Roost,
    SmackDown,
    SpikyShield,
    Stall,
    Substitute,
    Taunt,
    ThroatChop,
    Torment,
    Trapped,
    Trapper,
    TwoTurnMove,
    Unburden,
    Uproar,
);
