//! What each condition on a Pokémon ([`Volatile`]) does: the hook tables each variant is
//! tied to, for the event runner and for the condition's own life (when it acts at the end
//! of the turn, how it ends), and what it does as it runs out that can fail.

use super::choicelock;
use super::commanding;
use super::confusion;
use super::flinch;
use super::gem;
use super::healblock;
use super::lockedmove;
use super::metronome;
use super::partiallytrapped;
use super::stall;
use super::trapped;
use super::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::moves::allyswitch;
use crate::moves::aquaring;
use crate::moves::attract;
use crate::moves::banefulbunker;
use crate::moves::beakblast;
use crate::moves::charge;
use crate::moves::chillyreception;
use crate::moves::counter;
use crate::moves::curse;
use crate::moves::destinybond;
use crate::moves::disable;
use crate::moves::dragoncheer;
use crate::moves::electrify;
use crate::moves::encore;
use crate::moves::endure;
use crate::moves::fling;
use crate::moves::focusenergy;
use crate::moves::focuspunch;
use crate::moves::followme;
use crate::moves::gastroacid;
use crate::moves::glaiverush;
use crate::moves::helpinghand;
use crate::moves::imprison;
use crate::moves::ingrain;
use crate::moves::kingsshield;
use crate::moves::leechseed;
use crate::moves::lockon;
use crate::moves::magnetrise;
use crate::moves::minimize;
use crate::moves::noretreat;
use crate::moves::octolock;
use crate::moves::perishsong;
use crate::moves::powertrick;
use crate::moves::protect;
use crate::moves::roost;
use crate::moves::saltcure;
use crate::moves::smackdown;
use crate::moves::sparklingaria;
use crate::moves::spikyshield;
use crate::moves::stockpile;
use crate::moves::substitute;
use crate::moves::syrupbomb;
use crate::moves::taunt;
use crate::moves::throatchop;
use crate::moves::torment;
use crate::moves::uproar;
use crate::moves::yawn;
use crate::{effects, recharge, semi_invulnerable, two_turn};

impl Volatile {
    /// What it does at the moments the event runner runs (`event_runner.rs`).
    pub(crate) const fn events(&self) -> &'static Hooks {
        match self {
            Self::Attract(_) => &attract::EVENTS,
            Self::Bounce(_) | Self::Fly(_) => &semi_invulnerable::IN_THE_AIR_EVENTS,
            Self::Charge(_) => &charge::EVENTS,
            Self::ChillyReception(_) => &chillyreception::EVENTS,
            Self::ChoiceLock(_) => &choicelock::EVENTS,
            Self::Commanded(_) => &commanding::COMMANDED_EVENTS,
            Self::Commanding(_) => &commanding::COMMANDING_EVENTS,
            Self::Confusion(_) => &confusion::EVENTS,
            Self::Counter(_) => &counter::COUNTER_EVENTS,
            Self::DestinyBond(_) => &destinybond::EVENTS,
            Self::MirrorCoat(_) => &counter::MIRROR_COAT_EVENTS,
            Self::Dig(_) => &semi_invulnerable::DIG_EVENTS,
            Self::Dive(_) => &semi_invulnerable::DIVE_EVENTS,
            Self::Disable(_) => &disable::EVENTS,
            Self::Electrify(_) => &electrify::EVENTS,
            Self::Encore(_) => &encore::EVENTS,
            Self::Endure(_) => &endure::EVENTS,
            Self::FlashFire(_) => &effects::FLASH_FIRE_EVENTS,
            Self::Fling(_) => &fling::EVENTS,
            Self::Flinch(_) => &flinch::EVENTS,
            Self::FocusPunch(_) => &focuspunch::EVENTS,
            Self::Gem(_) => &gem::EVENTS,
            Self::GlaiveRush(_) => &glaiverush::EVENTS,
            Self::HealBlock(_) => &healblock::EVENTS,
            Self::HelpingHand(_) => &helpinghand::EVENTS,
            Self::Imprison(_) => &imprison::EVENTS,
            Self::Ingrain(_) => &ingrain::EVENTS,
            Self::NoRetreat(_) => &noretreat::EVENTS,
            Self::Octolock(_) => &octolock::CONDITION_EVENTS,
            Self::LockOn(_) => &lockon::EVENTS,
            Self::LockedMove(_) => &lockedmove::EVENTS,
            Self::Metronome(_) => &metronome::EVENTS,
            Self::Minimize(_) => &minimize::EVENTS,
            Self::MustRecharge(_) => &recharge::EVENTS,
            Self::PartiallyTrapped(_) => &partiallytrapped::EVENTS,
            Self::PhantomForce(_) => &semi_invulnerable::PHANTOM_FORCE_EVENTS,
            Self::Protect(_) => &protect::EVENTS,
            Self::BanefulBunker(_) => &banefulbunker::EVENTS,
            Self::BeakBlast(_) => &beakblast::EVENTS,
            Self::KingsShield(_) => &kingsshield::EVENTS,
            Self::SpikyShield(_) => &spikyshield::EVENTS,
            Self::Substitute(_) => &substitute::EVENTS,
            Self::SyrupBomb(_) => &syrupbomb::EVENTS,
            Self::Taunt(_) => &taunt::EVENTS,
            Self::ThroatChop(_) => &throatchop::EVENTS,
            Self::Torment(_) => &torment::EVENTS,
            Self::Trapped(_) => &trapped::TRAPPED_EVENTS,
            Self::TwoTurnMove(_) => &two_turn::EVENTS,
            Self::Unburden(_) => &effects::UNBURDEN_EVENTS,
            Self::Uproar(_) => &uproar::EVENTS,
            _ => &Hooks::NONE,
        }
    }

    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::Attract(_) => &attract::CONDITION,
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
            Self::Commanded(_) => &commanding::COMMANDED,
            Self::Commanding(_) => &commanding::COMMANDING,
            Self::Confusion(_) => &confusion::HOOKS,
            Self::Counter(_) | Self::MirrorCoat(_) => &counter::CONDITION,
            Self::Curse(_) => &curse::CONDITION,
            Self::DestinyBond(_) => &destinybond::CONDITION,
            Self::Disable(_) => &disable::CONDITION,
            Self::DragonCheer(_) => &dragoncheer::CONDITION,
            Self::Electrify(_) => &electrify::CONDITION,
            Self::Encore(_) => &encore::CONDITION,
            Self::Endure(_) => &endure::CONDITION,
            Self::FlashFire(_) => &effects::FLASH_FIRE_CONDITION,
            Self::Fling(_) => &fling::CONDITION,
            Self::Flinch(_) => &flinch::HOOKS,
            Self::FocusEnergy(_) => &focusenergy::CONDITION,
            Self::FocusPunch(_) => &focuspunch::CONDITION,
            Self::FollowMe(_) | Self::RagePowder(_) => &followme::CONDITION,
            Self::AllySwitch(_) => &allyswitch::CONDITION,
            Self::AquaRing(_) => &aquaring::CONDITION,
            Self::GastroAcid(_) => &gastroacid::CONDITION,
            Self::Gem(_) => &gem::HOOKS,
            Self::GlaiveRush(_) => &glaiverush::CONDITION,
            Self::HealBlock(_) => &healblock::CONDITION,
            Self::HelpingHand(_) => &helpinghand::CONDITION,
            Self::Imprison(_) => &imprison::CONDITION,
            Self::Metronome(_) => &metronome::HOOKS,
            Self::Minimize(_) => &minimize::CONDITION,
            Self::Ingrain(_) => &ingrain::CONDITION,
            Self::NoRetreat(_) => &noretreat::CONDITION,
            Self::Octolock(_) => &octolock::CONDITION,
            Self::LeechSeed(_) => &leechseed::CONDITION,
            Self::LockOn(_) => &lockon::CONDITION,
            Self::LockedMove(_) => &lockedmove::CONDITION,
            Self::PartiallyTrapped(_) => &partiallytrapped::HOOKS,
            Self::MagnetRise(_) => &magnetrise::CONDITION,
            Self::MustRecharge(_) => &recharge::CONDITION,
            Self::PerishSong(_) => &perishsong::CONDITION,
            Self::BeakBlast(_) => &beakblast::CONDITION,
            Self::BanefulBunker(_)
            | Self::KingsShield(_)
            | Self::Protect(_)
            | Self::SpikyShield(_) => &protect::CONDITION,
            Self::Roost(_) => &roost::CONDITION,
            Self::SaltCure(_) => &saltcure::CONDITION,
            Self::SmackDown(_) => &smackdown::CONDITION,
            Self::SparklingAria(_) => &sparklingaria::CONDITION,
            Self::PowerTrick(_) => &powertrick::CONDITION,
            Self::Stall(_) => &stall::HOOKS,
            Self::Stockpile(_) => &stockpile::CONDITION,
            Self::Substitute(_) => &substitute::CONDITION,
            Self::SyrupBomb(_) => &syrupbomb::CONDITION,
            Self::Taunt(_) => &taunt::CONDITION,
            Self::Torment(_) => &torment::CONDITION,
            Self::ThroatChop(_) => &throatchop::CONDITION,
            Self::Trapped(_) => &trapped::TRAPPED,
            Self::Trapper(_) => &trapped::TRAPPER,
            Self::TwoTurnMove(_) => &two_turn::CONDITION,
            Self::Unburden(_) => &effects::UNBURDEN_CONDITION,
            Self::Uproar(_) => &uproar::CONDITION,
            Self::Yawn(_) => &yawn::CONDITION,
        }
    }

    /// What the condition does once it has run out at the end of the turn, beyond its
    /// end handler, where that can fail: the rampage's confusion, which rolls
    /// (`lockedmove.rs`), and the sleep Yawn's drowsiness ends in (`moves/yawn.rs`).
    ///
    /// # Errors
    ///
    /// If it returns one.
    pub(super) fn ran_out(
        self,
        battle: &mut crate::battle::Battle<'_>,
        holder: crate::PokemonId,
    ) -> Result<(), crate::StepError> {
        match self {
            Self::LockedMove(locked) => lockedmove::ended(battle, holder, locked),
            Self::Yawn(state) => yawn::ran_out(battle, holder, state),
            _ => Ok(()),
        }
    }
}
