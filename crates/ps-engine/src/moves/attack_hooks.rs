//! What a ported attack does beyond its data: [`AttackHooks`], one optional hook for
//! each point of an attack its code acts at, from whether it goes on once its `move`
//! line is written to what it does once a hit is done, and the shapes of those hooks.
//! Each attack's file under `moves/` fills in the ones it needs, and [`attack_hooks`]
//! maps each attack to its table.

use ps_data::Accuracy;

use super::Usable;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::status_guards::Refusal;
use crate::{MoveId, PokemonId, StepError};

/// What an attack does to a target on hitting it, given its user and the target.
pub(crate) type OnHit = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<(), StepError>;

/// An attack's accuracy against a target, given its user and the target, if it changes.
pub(crate) type AccuracyFor = fn(&Battle<'_>, PokemonId, PokemonId) -> Option<Accuracy>;

/// What an attack's side effect does to the target of a hit.
pub(crate) type OnSideEffect = fn(&mut Battle<'_>, &Hit<'_>) -> Result<(), StepError>;

/// What a ported attack does beyond its data. Each is optional.
#[derive(Clone, Copy)]
pub(crate) struct AttackHooks {
    /// Whether it has no power against a target, given its user and the target, as
    /// Pollen Puff's `onTryHit` makes it against an ally. It then does no damage, and
    /// rolls nothing for damage, as Showdown's `getDamage` with no power.
    pub powerless: Option<fn(&Battle<'_>, PokemonId, PokemonId) -> bool>,
    /// Its accuracy against a target, given its user and the target, if not its data's,
    /// as Thunder's `onModifyMove` makes it in rain or sun.
    pub accuracy: Option<AccuracyFor>,
    /// Its power against a target on one hit, if not its data's, as Showdown's
    /// `basePowerCallback`: Triple Axel's grows with each hit. It's asked before the
    /// critical hit is rolled, and may run events, as Gyro Ball's asks for Speed.
    pub power: Option<Power>,
    /// The damage it does to a target, given its user and the target, worked out its
    /// own way, as Showdown's `damageCallback`. Nothing is rolled for it. It may change
    /// the battle, as Final Gambit's makes its user faint.
    pub damage: Option<fn(&mut Battle<'_>, PokemonId, PokemonId) -> u32>,
    /// What it does to a target on hitting it, after any damage, as Showdown's `onHit`.
    pub hit: Option<OnHit>,
    /// What it does as a hit is about to reach its first target, given its user and that
    /// target, before a substitute can take the hit, as Showdown's own `onTryHit` for an
    /// attack: Poltergeist names the target's item. No ported attack's stops the hit.
    pub try_hit: Option<OnHit>,
    /// What its `self` effect's code does to its user once a hit is done, as its
    /// `self.onHit`: Burn Up takes away its user's Fire type (`side_effects.rs`).
    pub self_hit: Option<SelfHit>,
    /// What it does to a target its hit did damage to, even 0, once the target's effects
    /// have reacted to the damage, as Showdown's `onAfterHit`: Knock Off knocks off the
    /// target's item. Not to a target behind a substitute.
    pub after_hit: Option<OnHit>,
    /// What its side effect's code does once the side effect's chance comes up, as the
    /// side effect's `onHit`. ps-data has the side effect, but not its code. Not for a
    /// side effect an effect added, as King's Rock's flinch (`side_effects.rs`).
    pub side_effect: Option<OnSideEffect>,
    /// What it does to its user when it reaches none of its targets, as Showdown's
    /// `onMoveFail`.
    pub move_fail: Option<MoveFail>,
    /// Whether it goes on once its `move` line is written, given its user, the move and
    /// the Pokémon it's aimed at, as Showdown's `onTryMove`. A two-turn move stops
    /// there as it charges (`two_turn.rs`).
    pub try_move: Option<TryMove>,
    /// Whether it can be used at all, as Showdown's `onTry`, called with its user once
    /// its targets are known: `None` if it can, or how it failed, as `MoveHooks::try_use`.
    pub try_use: Option<fn(&mut Battle<'_>, PokemonId) -> Option<Refusal>>,
    /// The same check, given its first target too, as Poltergeist's fails against a
    /// target with no item.
    pub try_use_against: Option<TryUseAgainst>,
    /// What it does instead of hitting, given its user and its target, as Future Sight's
    /// `onTry` sets up its attack to land later: `None` if it worked, or how it failed,
    /// having said why. Either way, the move hits nobody now.
    pub instead: Option<Instead>,
}

/// An attack's check that it can be used at all, given its user and its first target:
/// `None` if it can, or how it failed.
pub(crate) type TryUseAgainst = fn(&Battle<'_>, PokemonId, PokemonId) -> Option<Refusal>;

/// An attack's power against a target on one hit, worked out its own way.
pub(crate) type Power = fn(&mut Battle<'_>, &Hit<'_>) -> Result<u32, StepError>;

/// What an attack does to its user when it reaches none of its targets, given the move as
/// it's being used and its user.
pub(crate) type MoveFail = fn(&mut Battle<'_>, &Usable, PokemonId) -> Result<(), StepError>;

/// What the code of an attack's `self` effect does to its user.
pub(crate) type SelfHit = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

/// What a move does instead of hitting, called with its user and its target: `None` if
/// it worked, or how it failed.
pub(crate) type Instead = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Option<Refusal>;

/// A move's `onTryMove`, called with its user, the move as it's being used, the position
/// it was aimed at, and whom it's aimed at now, Showdown's `target` once the targets are
/// known. It gives how the move went if it stops it, as Showdown's `null` or `false`,
/// or `None` if the move goes on.
pub(crate) type TryMove = fn(
    &mut Battle<'_>,
    PokemonId,
    &mut Usable,
    Option<PokemonId>,
) -> Result<Option<crate::MoveResult>, StepError>;

impl AttackHooks {
    /// No hooks, to fill in the rest of a move's.
    pub const NONE: Self = Self {
        powerless: None,
        accuracy: None,
        power: None,
        damage: None,
        hit: None,
        try_hit: None,
        self_hit: None,
        after_hit: None,
        side_effect: None,
        move_fail: None,
        try_move: None,
        try_use: None,
        try_use_against: None,
        instead: None,
    };
}

/// What a ported attack does beyond its data, or `None` if it has no code in Showdown.
pub(super) fn attack_hooks(id: MoveId) -> Option<AttackHooks> {
    Some(match id.as_str() {
        "acrobatics" => super::acrobatics::HOOKS,
        "alluringvoice" => super::alluringvoice::ALLURING_VOICE,
        "assurance" => super::assurance::HOOKS,
        "aurawheel" => super::aurawheel::HOOKS,
        "avalanche" => super::avalanche::HOOKS,
        "beakblast" => super::beakblast::HOOKS,
        "beatup" => super::beatup::HOOKS,
        "belch" => super::belch::HOOKS,
        "blizzard" => super::blizzard::HOOKS,
        "brickbreak" | "psychicfangs" | "ragingbull" => super::brickbreak::HOOKS,
        "bounce" | "dig" | "dive" | "electroshot" | "fly" | "meteorbeam" | "phantomforce"
        | "skyattack" | "solarbeam" | "solarblade" => crate::two_turn::HOOKS,
        "bugbite" => super::bugbite::BUG_BITE,
        "burningjealousy" => super::alluringvoice::BURNING_JEALOUSY,
        "burnup" => super::burnup::BURN_UP,
        "ceaselessedge" => super::ceaselessedge::CEASELESS_EDGE,
        "comeuppance" | "metalburst" => super::comeuppance::HOOKS,
        "counter" => super::counter::COUNTER,
        "covet" => super::thief::COVET,
        "crushgrip" => super::crushgrip::CRUSH_GRIP,
        "direclaw" => super::direclaw::HOOKS,
        "clearsmog" => super::clearsmog::HOOKS,
        "doubleshock" => super::burnup::DOUBLE_SHOCK,
        "dragonenergy" | "eruption" | "waterspout" => super::dragonenergy::HOOKS,
        "eeriespell" => super::eeriespell::HOOKS,
        "electroball" => super::electroball::HOOKS,
        "endeavor" => super::endeavor::HOOKS,
        "fakeout" => super::fakeout::FAKE_OUT,
        "finalgambit" => super::finalgambit::HOOKS,
        "firstimpression" => super::fakeout::FIRST_IMPRESSION,
        "flail" | "reversal" => super::flail::HOOKS,
        "fling" => super::fling::HOOKS,
        "focuspunch" => super::focuspunch::HOOKS,
        "futuresight" => super::futuresight::HOOKS,
        "gyroball" => super::gyroball::HOOKS,
        "hardpress" => super::crushgrip::HARD_PRESS,
        "heatcrash" | "heavyslam" => super::heavyslam::HOOKS,
        "hex" | "infernalparade" => super::hex::HOOKS,
        "highjumpkick" | "axekick" | "supercellslam" => super::highjumpkick::HOOKS,
        "hurricane" => super::hurricane::HOOKS,
        "icespinner" => super::icespinner::HOOKS,
        "jawlock" => super::jawlock::HOOKS,
        "knockoff" => super::knockoff::HOOKS,
        "lastresort" => super::lastresort::HOOKS,
        "lastrespects" => super::lastrespects::HOOKS,
        "lowkick" | "grassknot" => super::lowkick::HOOKS,
        "mirrorcoat" => super::counter::MIRROR_COAT,
        "mortalspin" => super::rapidspin::MORTAL_SPIN,
        "payback" => super::payback::HOOKS,
        "pollenpuff" => super::pollenpuff::HOOKS,
        "pluck" => super::bugbite::PLUCK,
        "poltergeist" => super::poltergeist::HOOKS,
        "powertrip" | "storedpower" => super::storedpower::HOOKS,
        "ragefist" => super::ragefist::HOOKS,
        "rapidspin" => super::rapidspin::RAPID_SPIN,
        "risingvoltage" => super::risingvoltage::HOOKS,
        "round" => super::round::HOOKS,
        "shellsidearm" => super::shellsidearm::HOOKS,
        "smackdown" => super::smackdown::HOOKS,
        "snore" => super::snore::HOOKS,
        "spiritshackle" => super::spiritshackle::HOOKS,
        "spitup" => super::spitup::HOOKS,
        "steelbeam" => super::steelbeam::HOOKS,
        "steelroller" => super::steelroller::HOOKS,
        "stompingtantrum" | "temperflare" => super::stompingtantrum::HOOKS,
        "stoneaxe" => super::ceaselessedge::STONE_AXE,
        "struggle" => super::struggle::HOOKS,
        "suckerpunch" => super::suckerpunch::SUCKER_PUNCH,
        "superfang" => super::superfang::HOOKS,
        "terrainpulse" => super::terrainpulse::HOOKS,
        "thief" => super::thief::THIEF,
        "throatchop" => super::throatchop::HOOKS,
        "thunder" => super::thunder::HOOKS,
        "glaiverush" => super::glaiverush::HOOKS,
        "triattack" => super::triattack::HOOKS,
        "tripleaxel" => super::tripleaxel::HOOKS,
        "upperhand" => super::suckerpunch::UPPER_HAND,
        "outrage" | "petaldance" | "ragingfury" | "thrash" => super::rampage::HOOKS,
        "uproar" => super::uproar::HOOKS,
        "watershuriken" => super::watershuriken::HOOKS,
        "weatherball" => super::weatherball::HOOKS,
        // Moves whose only code is their own handler for an event (`events`), such as
        // `BasePower`, `Effectiveness`, `AfterMove` or `AfterMoveSecondarySelf`, or the
        // condition their side effect starts, which `side_effects.rs` starts, as Salt Cure's.
        "barbbarrage" | "expandingforce" | "facade" | "fellstinger" | "ficklebeam"
        | "flyingpress" | "freezedry" | "gravapple" | "grassyglide" | "lashout"
        | "mistyexplosion" | "orderup" | "saltcure" | "sparklingaria" | "syrupbomb"
        | "venoshock" => AttackHooks::NONE,
        _ => return None,
    })
}
