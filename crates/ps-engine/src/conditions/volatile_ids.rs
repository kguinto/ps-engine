//! What identifies each condition on a Pokémon ([`Volatile`]): Showdown's id for it and
//! the effect the log names it by ([`ConditionKind`]), and which variant holds each
//! condition's own state type ([`ConditionState`]), so a Pokémon's list can be searched
//! by type. A new condition adds a line to each.

use super::{
    AllySwitch, AquaRing, Attract, BanefulBunker, BeakBlast, Bounce, Charge, ChillyReception,
    ChoiceLock, Commanded, Commanding, Confusion, Curse, DestinyBond, Dig, Disable, Dive,
    DragonCheer, Electrify, Encore, Endure, FlashFire, Flinch, Fling, Fly, FocusEnergy, FocusPunch,
    FollowMe, GastroAcid, Gem, HealBlock, HelpingHand, Imprison, Ingrain, KingsShield, LeechSeed,
    LockOn, LockedMove, MagnetRise, Metronome, MustRecharge, NoRetreat, Octolock, PartiallyTrapped,
    PerishSong, PhantomForce, PowerTrick, Protect, RagePowder, Roost, SmackDown, SparklingAria,
    SpikyShield, Stall, Stockpile, Substitute, Taunt, ThroatChop, Torment, Trapped, Trapper,
    TwoTurnMove, Unburden, Uproar, Yawn, metronome,
};
use super::{ConditionKind, ConditionState, Volatile};
use super::{GlaiveRush, Minimize, SaltCure, SyrupBomb};
use crate::{AbilityId, ConditionId, Effect, MoveId};

impl ConditionKind for Volatile {
    fn id(&self) -> &'static str {
        match self {
            Self::AllySwitch(_) => "allyswitch",
            Self::AquaRing(_) => "aquaring",
            Self::Attract(_) => "attract",
            Self::BanefulBunker(_) => "banefulbunker",
            Self::BeakBlast(_) => "beakblast",
            Self::Bounce(_) => "bounce",
            Self::Charge(_) => "charge",
            Self::ChillyReception(_) => "chillyreception",
            Self::ChoiceLock(_) => "choicelock",
            Self::Commanded(_) => "commanded",
            Self::Commanding(_) => "commanding",
            Self::Confusion(_) => "confusion",
            Self::Counter(_) => "counter",
            Self::Curse(_) => "curse",
            Self::DestinyBond(_) => "destinybond",
            Self::Dig(_) => "dig",
            Self::Dive(_) => "dive",
            Self::Disable(_) => "disable",
            Self::DragonCheer(_) => "dragoncheer",
            Self::ElectroShot(_) => "electroshot",
            Self::Electrify(_) => "electrify",
            Self::Encore(_) => "encore",
            Self::Endure(_) => "endure",
            Self::FlashFire(_) => "flashfire",
            Self::Fling(_) => "fling",
            Self::Flinch(_) => "flinch",
            Self::Fly(_) => "fly",
            Self::FocusEnergy(_) => "focusenergy",
            Self::FocusPunch(_) => "focuspunch",
            Self::FollowMe(_) => "followme",
            Self::GastroAcid(_) => "gastroacid",
            Self::GlaiveRush(_) => "glaiverush",
            Self::Gem(_) => "gem",
            Self::HealBlock(_) => "healblock",
            Self::HelpingHand(_) => "helpinghand",
            Self::Imprison(_) => "imprison",
            Self::Metronome(_) => "metronome",
            Self::MeteorBeam(_) => "meteorbeam",
            Self::Ingrain(_) => "ingrain",
            Self::NoRetreat(_) => "noretreat",
            Self::Octolock(_) => "octolock",
            Self::KingsShield(_) => "kingsshield",
            Self::LeechSeed(_) => "leechseed",
            Self::LockOn(_) => "lockon",
            Self::Minimize(_) => "minimize",
            Self::SaltCure(_) => "saltcure",
            Self::SyrupBomb(_) => "syrupbomb",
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
            Self::PowerTrick(_) => "powertrick",
            Self::Protect(_) => "protect",
            Self::RagePowder(_) => "ragepowder",
            Self::Roost(_) => "roost",
            Self::SmackDown(_) => "smackdown",
            Self::SparklingAria(_) => "sparklingaria",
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
            | Self::Commanded(_)
            | Self::Commanding(_)
            | Self::Confusion(_)
            | Self::Flinch(_)
            | Self::Gem(_)
            | Self::HealBlock(_)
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
            | Self::AquaRing(_)
            | Self::Attract(_)
            | Self::BanefulBunker(_)
            | Self::BeakBlast(_)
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
            | Self::Electrify(_)
            | Self::Encore(_)
            | Self::Endure(_)
            | Self::Fling(_)
            | Self::Fly(_)
            | Self::FocusEnergy(_)
            | Self::FocusPunch(_)
            | Self::FollowMe(_)
            | Self::GastroAcid(_)
            | Self::GlaiveRush(_)
            | Self::Minimize(_)
            | Self::SaltCure(_)
            | Self::SyrupBomb(_)
            | Self::HelpingHand(_)
            | Self::Imprison(_)
            | Self::Ingrain(_)
            | Self::NoRetreat(_)
            | Self::Octolock(_)
            | Self::KingsShield(_)
            | Self::LeechSeed(_)
            | Self::LockOn(_)
            | Self::MagnetRise(_)
            | Self::MeteorBeam(_)
            | Self::MirrorCoat(_)
            | Self::PerishSong(_)
            | Self::PhantomForce(_)
            | Self::PowerTrick(_)
            | Self::Protect(_)
            | Self::RagePowder(_)
            | Self::Roost(_)
            | Self::SpikyShield(_)
            | Self::SkyAttack(_)
            | Self::SmackDown(_)
            | Self::SparklingAria(_)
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
    GlaiveRush,
    Minimize,
    SaltCure,
    SyrupBomb,
    AllySwitch,
    AquaRing,
    Attract,
    BanefulBunker,
    BeakBlast,
    Curse,
    DestinyBond,
    LeechSeed,
    Stockpile,
    Yawn,
    Bounce,
    Charge,
    ChillyReception,
    ChoiceLock,
    Commanded,
    Commanding,
    Confusion,
    Dig,
    Disable,
    Dive,
    DragonCheer,
    Electrify,
    Encore,
    Endure,
    FlashFire,
    Fling,
    Flinch,
    Fly,
    FocusEnergy,
    FocusPunch,
    FollowMe,
    GastroAcid,
    Gem,
    HealBlock,
    HelpingHand,
    Imprison,
    Ingrain,
    NoRetreat,
    Octolock,
    KingsShield,
    LockOn,
    LockedMove,
    MagnetRise,
    Metronome,
    MustRecharge,
    PartiallyTrapped,
    PerishSong,
    PhantomForce,
    PowerTrick,
    Protect,
    RagePowder,
    Roost,
    SmackDown,
    SparklingAria,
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

#[cfg(test)]
mod tests {
    use super::super::volatile::Volatile;
    use super::super::*;
    use crate::MoveId;
    use crate::conditions::ConditionKind;
    use crate::{PokemonId, Position};

    #[test]
    fn residual_ids_are_showdowns_and_saved_as_such() {
        for volatile in [
            Volatile::Curse(Curse {}),
            Volatile::DestinyBond(DestinyBond {}),
            Volatile::LeechSeed(LeechSeed {
                source_slot: Position::new(crate::SideId::P2, crate::Slot::B),
            }),
            Volatile::Stockpile(Stockpile {
                layers: 2,
                def: -2,
                spd: -1,
            }),
            Volatile::Yawn(Yawn {
                source: PokemonId {
                    side: crate::SideId::P2,
                    index: 0,
                },
            }),
        ] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], volatile.id());
            assert_eq!(volatile.effect().name().as_str(), volatile.id());
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
    }

    #[test]
    fn grounding_ids_are_showdowns_and_saved_as_such() {
        for volatile in [Volatile::Roost(Roost {}), Volatile::SmackDown(SmackDown {})] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], volatile.id());
            assert_eq!(volatile.effect().name().as_str(), volatile.id());
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
    }

    #[test]
    fn priority_charge_ids_are_showdowns_and_saved_as_such() {
        for volatile in [
            Volatile::BeakBlast(BeakBlast {}),
            Volatile::ChillyReception(ChillyReception {}),
        ] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], volatile.id());
            assert_eq!(volatile.effect().name().as_str(), volatile.id());
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
    }

    #[test]
    fn ids_are_showdowns_and_saved_as_such() {
        let lock = MoveId::new("closecombat").unwrap();
        for volatile in [
            Volatile::Charge(Charge {}),
            Volatile::DragonCheer(DragonCheer { dragon: true }),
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
            Volatile::FocusEnergy(FocusEnergy {}),
            Volatile::Uproar(Uproar {}),
            Volatile::Encore(Encore { move_id: lock }),
            Volatile::LockedMove(LockedMove {
                move_id: lock,
                true_duration: 2,
            }),
            Volatile::Attract(Attract {
                source: PokemonId {
                    side: crate::SideId::P2,
                    index: 1,
                },
            }),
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
            Volatile::BanefulBunker(BanefulBunker {}),
            Volatile::KingsShield(KingsShield {}),
            Volatile::SpikyShield(SpikyShield {}),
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

    #[test]
    fn focus_punch_and_heal_block_ids_are_showdowns_and_saved_as_such() {
        let focus = Volatile::FocusPunch(FocusPunch { lost_focus: true });
        for volatile in [focus.clone(), Volatile::HealBlock(HealBlock {})] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], volatile.id());
            assert_eq!(volatile.effect().name().as_str(), volatile.id());
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
        assert_eq!(serde_json::to_value(focus).unwrap()["lostFocus"], true);
    }

    #[test]
    fn aqua_ring_id_is_showdowns_and_saved_as_such() {
        let volatile = Volatile::AquaRing(AquaRing {});
        let json = serde_json::to_value(&volatile).unwrap();
        assert_eq!(json["id"], "aquaring");
        assert_eq!(volatile.effect().name().as_str(), volatile.id());
        assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
    }
}
