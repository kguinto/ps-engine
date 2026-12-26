//! What the engine knows about moves: who they can be aimed at, and which it can use.
//!
//! Most status moves have no code of their own in Showdown: what they do is all in their
//! data, such as Swords Dance's `boosts` or Recover's `heal`. The engine uses any of
//! those whose data asks only for what it has: raising and lowering stats, healing the
//! user, giving a status, as Thunder Wave, Toxic and Spore do, and forcing the target
//! out, as Roar does, aimed at one Pokémon. Those that don't force anyone out can also
//! be aimed at more than one, as Sweet Scent is at both foes (`status_move.rs`). Powder
//! moves such as Spore don't affect Grass types (`hit_steps.rs`). A move with code of
//! its own (`effects_with_code.rs`) is used only if it's ported, in a file of its own under
//! `moves/`. Ported moves can also be aimed at the whole field or either side, as Trick
//! Room, Tailwind and Stealth Rock are, and their code does what their data's condition,
//! weather or switching asks, as Revival Blessing's and Chilly Reception's do, and Baton
//! Pass's and Shed Tail's switches pass things on to the Pokémon that comes in
//! (`self_switch.rs`). A ported move can also act before any move is used in the turn
//! (`priority_charge.rs`), say something as its user goes to use it, use another move
//! from inside itself, as Sleep Talk does (`called_move.rs`), move up another Pokémon's
//! action, as Round does, or add one, as Instruct does (`prioritized.rs`), and be usable while asleep, as Snore is
//! (`conditions/sleep.rs`). Attacks with no
//! code are used if they hit one Pokémon or everyone next to their user, once or 2 to 5
//! times, with nothing more than damage, draining, recoil, changes to the user's stats,
//! switching the user out, as U-turn does, forcing the target out, breaking protection,
//! as Feint does, partially trapping the target, as Whirlpool does
//! (`conditions/partiallytrapped.rs`), and side effects that change stats, give a status,
//! or make the target flinch or confused, and one-hit knockout moves such as Fissure
//! (`hit_steps.rs`, `damage.rs`, `attack.rs`). An attack can be aimed at a foe at random,
//! as Struggle is, which a Pokémon uses when it has no other move it can
//! (`moves/struggle.rs`). Attacks with code of their own are used if it's ported too,
//! with hooks for the points of an attack it acts at (`AttackHooks`), as Dragon Energy's,
//! Pollen Puff's, Steel Beam's, Super Fang's, Throat Chop's, Thunder's and Tri Attack's
//! are, two-turn moves such as Bounce, which charge first (`two_turn.rs`), moves aimed
//! their own way that hit back at whoever hurt their user, as Counter and Comeuppance do
//! (`moves/counter.rs`, `moves/comeuppance.rs`), and Future Sight, which lands at the end
//! of a later turn (`moves/futuresight.rs`). Anything else stops the battle with an error
//! naming it when it's used.

mod acrobatics;
mod acupressure;
mod assurance;
mod aurawheel;
pub(crate) mod auroraveil;
mod avalanche;
mod batonpass;
mod beatup;
mod belch;
pub(crate) mod bellydrum;
mod blizzard;
pub(crate) mod brickbreak;
mod bugbite;
pub(crate) mod charge;
pub(crate) mod chillyreception;
mod clangoroussoul;
mod clearsmog;
pub(crate) mod comeuppance;
mod copycat;
mod corrosivegas;
pub(crate) mod counter;
mod crushgrip;
mod curse;
mod direclaw;
pub(crate) mod disable;
mod doodle;
pub(crate) mod dragoncheer;
mod dragonenergy;
mod electroball;
mod endeavor;
pub(crate) mod endure;
mod entrainment;
mod expandingforce;
pub(crate) mod facade;
mod fakeout;
mod fellstinger;
mod ficklebeam;
mod finalgambit;
mod flail;
pub(crate) mod fling;
mod flyingpress;
mod freezedry;
pub(crate) mod futuresight;
pub(crate) mod gastroacid;
mod grassyglide;
mod gravapple;
pub(crate) mod gravity;
mod growth;
mod gyroball;
mod haze;
mod healbell;
pub(crate) mod healingwish;
mod healpulse;
mod heavyslam;
pub(crate) mod helpinghand;
mod hex;
mod highjumpkick;
mod hurricane;
mod icespinner;
pub(crate) mod imprison;
pub(crate) mod ingrain;
mod instruct;
pub(crate) mod knockoff;
mod lashout;
mod lastresort;
mod lastrespects;
pub(crate) mod lightscreen;
pub(crate) mod lockon;
mod lowkick;
pub(crate) mod magicroom;
mod magneticflux;
pub(crate) mod magnetrise;
mod meanlook;
mod mistyexplosion;
mod moonlight;
mod painsplit;
mod partingshot;
mod payback;
pub(crate) mod perishsong;
mod pollenpuff;
mod poltergeist;
pub(crate) mod protect;
mod psychup;
mod ragefist;
mod ragingbull;
mod recycle;
pub(crate) mod reflect;
mod rest;
pub(crate) mod revivalblessing;
mod risingvoltage;
mod roleplay;
mod round;
pub(crate) mod safeguard;
mod shedtail;
mod shellsidearm;
mod side_condition;
mod simplebeam;
mod skillswap;
mod sleeptalk;
mod snore;
mod spite;
mod stageswap;
pub(crate) mod stealthrock;
mod steelbeam;
mod steelroller;
mod stompingtantrum;
mod storedpower;
mod strengthsap;
pub(crate) mod struggle;
mod stuffcheeks;
pub(crate) mod substitute;
mod superfang;
pub(crate) mod tailwind;
pub(crate) mod taunt;
mod teatime;
mod terrain;
mod terrainpulse;
pub(crate) mod thief;
pub(crate) mod throatchop;
mod thunder;
mod topsyturvy;
pub(crate) mod torment;
pub(crate) mod toxicspikes;
mod triattack;
mod trick;
pub(crate) mod trickroom;
mod tripleaxel;
mod usable;
mod venoshock;
mod watershuriken;
mod weather;
mod weatherball;
pub(crate) mod wish;
pub(crate) mod wonderroom;
mod worryseed;
mod yawn;

pub(crate) use usable::{IgnoredImmunity, Usable, partially_traps, usable};

use ps_data::{Accuracy, BoostsTable, Move};

use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::Hooks;
use crate::status_guards::Refusal;
use crate::{BoostStat, MoveId, MoveTarget, Pokemon, PokemonId, Position, StepError, TypeName};

/// What a ported move does beyond its data, each called with its user and target.
#[derive(Clone, Copy)]
pub(crate) struct MoveHooks {
    /// Whether it can be used at all, as Showdown's `onTry`, called with its user once
    /// the log says it was used: `None` if it can, or how it failed, having said why.
    /// Failing loudly writes `-fail` and marks the move `[still]`.
    pub try_use: Option<fn(&mut Battle<'_>, PokemonId) -> Option<Refusal>>,
    /// Whether it can hit, as Showdown's `onTryHit`. If not, the move fails.
    pub try_hit: Option<fn(&Battle<'_>, PokemonId, PokemonId) -> bool>,
    /// What it does on hitting, as Showdown's `onHit` or the condition it starts. It
    /// says whether it did anything.
    pub hit: fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<bool, StepError>,
}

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
    /// What it does to a target its hit did damage to, even 0, once the target's effects
    /// have reacted to the damage, as Showdown's `onAfterHit`: Knock Off knocks off the
    /// target's item. Not to a target behind a substitute.
    pub after_hit: Option<OnHit>,
    /// What its side effect's code does once the side effect's chance comes up, as the
    /// side effect's `onHit`. ps-data has the side effect, but not its code.
    pub side_effect: Option<OnSideEffect>,
    /// What it does to its user when it reaches none of its targets, as Showdown's
    /// `onMoveFail`.
    pub move_fail: Option<MoveFail>,
    /// Whether it goes on once its `move` line is written, given its user, its id and
    /// the position it was aimed at, as Showdown's `onTryMove`. A two-turn move stops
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

/// What a move does instead of hitting, called with its user and its target: `None` if
/// it worked, or how it failed.
pub(crate) type Instead = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Option<Refusal>;

/// A move's `onTryMove`, called with its user, its id and the position it was aimed at.
/// It says whether the move goes on.
pub(crate) type TryMove =
    fn(&mut Battle<'_>, PokemonId, MoveId, Option<Position>) -> Result<bool, StepError>;

impl AttackHooks {
    /// No hooks, to fill in the rest of a move's.
    pub const NONE: Self = Self {
        powerless: None,
        accuracy: None,
        power: None,
        damage: None,
        hit: None,
        try_hit: None,
        after_hit: None,
        side_effect: None,
        move_fail: None,
        try_move: None,
        try_use: None,
        try_use_against: None,
        instead: None,
    };
}

/// Moves whose data lists the stats they change in an order other than ps-data's.
/// Showdown changes them in the order it lists them, which the log shows.
const LISTED_ORDER: [(&str, &[BoostStat]); 2] = [
    (
        "shellsmash",
        &[
            BoostStat::Def,
            BoostStat::Spd,
            BoostStat::Atk,
            BoostStat::Spa,
            BoostStat::Spe,
        ],
    ),
    ("shiftgear", &[BoostStat::Spe, BoostStat::Atk]),
];

/// What a ported move does beyond its data, or `None` if it has no code in Showdown.
fn hooks(id: MoveId) -> Option<MoveHooks> {
    Some(match id.as_str() {
        "acupressure" => acupressure::HOOKS,
        "auroraveil" => auroraveil::HOOKS,
        "batonpass" => batonpass::HOOKS,
        "bellydrum" => bellydrum::HOOKS,
        "charge" => charge::HOOKS,
        "curse" => curse::HOOKS,
        "disable" => disable::HOOKS,
        "doodle" => doodle::HOOKS,
        "dragoncheer" => dragoncheer::HOOKS,
        "endure" => endure::HOOKS,
        "entrainment" => entrainment::HOOKS,
        "gastroacid" => gastroacid::HOOKS,
        "gravity" => gravity::HOOKS,
        "chillyreception" => chillyreception::HOOKS,
        "copycat" => copycat::HOOKS,
        "corrosivegas" => corrosivegas::HOOKS,
        "growth" => growth::HOOKS,
        "haze" => haze::HOOKS,
        "healbell" => healbell::HOOKS,
        "healingwish" => healingwish::HOOKS,
        "healpulse" => healpulse::HOOKS,
        "helpinghand" => helpinghand::HOOKS,
        "imprison" => imprison::HOOKS,
        "ingrain" => ingrain::HOOKS,
        "instruct" => instruct::HOOKS,
        "lightscreen" => lightscreen::HOOKS,
        "lockon" => lockon::HOOKS,
        "magicroom" => magicroom::HOOKS,
        "magnetrise" => magnetrise::HOOKS,
        "block" | "meanlook" => meanlook::HOOKS,
        "clangoroussoul" => clangoroussoul::HOOKS,
        "moonlight" => moonlight::MOONLIGHT,
        "morningsun" => moonlight::MORNING_SUN,
        "painsplit" => painsplit::HOOKS,
        "partingshot" => partingshot::HOOKS,
        "perishsong" => perishsong::HOOKS,
        "protect" => protect::HOOKS,
        "recycle" => recycle::HOOKS,
        "reflect" => reflect::HOOKS,
        "rest" => rest::HOOKS,
        "revivalblessing" => revivalblessing::HOOKS,
        "roleplay" => roleplay::HOOKS,
        "safeguard" => safeguard::HOOKS,
        "shedtail" => shedtail::HOOKS,
        "simplebeam" => simplebeam::HOOKS,
        "skillswap" => skillswap::HOOKS,
        "sleeptalk" => sleeptalk::HOOKS,
        "spite" => spite::HOOKS,
        "stealthrock" => stealthrock::HOOKS,
        "stuffcheeks" => stuffcheeks::HOOKS,
        "substitute" => substitute::HOOKS,
        "synthesis" => moonlight::SYNTHESIS,
        "tailwind" => tailwind::HOOKS,
        "taunt" => taunt::HOOKS,
        "teatime" => teatime::HOOKS,
        "torment" => torment::HOOKS,
        "toxicspikes" => toxicspikes::HOOKS,
        "trick" => trick::TRICK,
        "switcheroo" => trick::SWITCHEROO,
        "trickroom" => trickroom::HOOKS,
        "electricterrain" => terrain::ELECTRIC,
        "grassyterrain" => terrain::GRASSY,
        "guardswap" => stageswap::GUARD_SWAP,
        "magneticflux" => magneticflux::HOOKS,
        "mistyterrain" => terrain::MISTY,
        "powerswap" => stageswap::POWER_SWAP,
        "psychicterrain" => terrain::PSYCHIC,
        "psychup" => psychup::HOOKS,
        "raindance" => weather::RAIN_DANCE,
        "sunnyday" => weather::SUNNY_DAY,
        "sandstorm" => weather::SANDSTORM,
        "snowscape" => weather::SNOWSCAPE,
        "strengthsap" => strengthsap::HOOKS,
        "topsyturvy" => topsyturvy::HOOKS,
        "wonderroom" => wonderroom::HOOKS,
        "wish" => wish::HOOKS,
        "worryseed" => worryseed::HOOKS,
        "yawn" => yawn::HOOKS,
        _ => return None,
    })
}

/// What a ported attack does beyond its data, or `None` if it has no code in Showdown.
fn attack_hooks(id: MoveId) -> Option<AttackHooks> {
    Some(match id.as_str() {
        "acrobatics" => acrobatics::HOOKS,
        "assurance" => assurance::HOOKS,
        "aurawheel" => aurawheel::HOOKS,
        "avalanche" => avalanche::HOOKS,
        "beatup" => beatup::HOOKS,
        "belch" => belch::HOOKS,
        "blizzard" => blizzard::HOOKS,
        "brickbreak" | "psychicfangs" | "ragingbull" => brickbreak::HOOKS,
        "bounce" | "dig" | "phantomforce" => crate::two_turn::HOOKS,
        "bugbite" => bugbite::BUG_BITE,
        "comeuppance" | "metalburst" => comeuppance::HOOKS,
        "counter" => counter::COUNTER,
        "covet" => thief::COVET,
        "crushgrip" => crushgrip::CRUSH_GRIP,
        "direclaw" => direclaw::HOOKS,
        "clearsmog" => clearsmog::HOOKS,
        "dragonenergy" | "eruption" | "waterspout" => dragonenergy::HOOKS,
        "electroball" => electroball::HOOKS,
        "endeavor" => endeavor::HOOKS,
        "fakeout" => fakeout::FAKE_OUT,
        "finalgambit" => finalgambit::HOOKS,
        "firstimpression" => fakeout::FIRST_IMPRESSION,
        "flail" | "reversal" => flail::HOOKS,
        "fling" => fling::HOOKS,
        "futuresight" => futuresight::HOOKS,
        "gyroball" => gyroball::HOOKS,
        "hardpress" => crushgrip::HARD_PRESS,
        "heatcrash" | "heavyslam" => heavyslam::HOOKS,
        "hex" | "infernalparade" => hex::HOOKS,
        "highjumpkick" | "axekick" | "supercellslam" => highjumpkick::HOOKS,
        "hurricane" => hurricane::HOOKS,
        "icespinner" => icespinner::HOOKS,
        "knockoff" => knockoff::HOOKS,
        "lastresort" => lastresort::HOOKS,
        "lastrespects" => lastrespects::HOOKS,
        "lowkick" | "grassknot" => lowkick::HOOKS,
        "mirrorcoat" => counter::MIRROR_COAT,
        "payback" => payback::HOOKS,
        "pollenpuff" => pollenpuff::HOOKS,
        "pluck" => bugbite::PLUCK,
        "poltergeist" => poltergeist::HOOKS,
        "powertrip" | "storedpower" => storedpower::HOOKS,
        "ragefist" => ragefist::HOOKS,
        "risingvoltage" => risingvoltage::HOOKS,
        "round" => round::HOOKS,
        "shellsidearm" => shellsidearm::HOOKS,
        "snore" => snore::HOOKS,
        "steelbeam" => steelbeam::HOOKS,
        "steelroller" => steelroller::HOOKS,
        "stompingtantrum" | "temperflare" => stompingtantrum::HOOKS,
        "struggle" => struggle::HOOKS,
        "superfang" => superfang::HOOKS,
        "terrainpulse" => terrainpulse::HOOKS,
        "thief" => thief::THIEF,
        "throatchop" => throatchop::HOOKS,
        "thunder" => thunder::HOOKS,
        "triattack" => triattack::HOOKS,
        "tripleaxel" => tripleaxel::HOOKS,
        "watershuriken" => watershuriken::HOOKS,
        "weatherball" => weatherball::HOOKS,
        // Moves whose only code is their own handler for an event (`events`), such as
        // `BasePower`, `Effectiveness` or `AfterMoveSecondarySelf`.
        "barbbarrage" | "expandingforce" | "facade" | "fellstinger" | "ficklebeam"
        | "flyingpress" | "freezedry" | "gravapple" | "grassyglide" | "lashout"
        | "mistyexplosion" | "venoshock" => AttackHooks::NONE,
        _ => return None,
    })
}

/// Whether the engine has a move that Showdown has code for (`porting.rs`).
pub(crate) fn is_ported(id: MoveId) -> bool {
    hooks(id).is_some() || attack_hooks(id).is_some()
}

/// What a move does before any move is used in the turn, called with its user.
pub(crate) type Charge = fn(&mut Battle<'_>, PokemonId);

/// What a ported move does before any move is used in the turn, as Showdown's
/// `priorityChargeCallback` (`priority_charge.rs`), called with its user.
pub(crate) fn charge(id: MoveId) -> Option<Charge> {
    match id.as_str() {
        "chillyreception" => Some(chillyreception::charge),
        _ => None,
    }
}

/// A move's own hook table, for the moments the event runner runs (`event_runner.rs`),
/// such as its `onModifyType` (`modify_type.rs`), its `onModifyMove` (`modify_move.rs`),
/// its `onTryImmunity` (`hit_immunity.rs`), its `onBasePower` (`damage/base_power.rs`)
/// and its `onEffectiveness` (`damage/effectiveness.rs`), and for its own
/// callbacks, such as `beforeTurnCallback`
/// (`before_turn.rs`). A move in a Pokémon's moveset that isn't ported can still have
/// one, for what it does before it's used, as Last Resort's `onDisableMove`.
pub(crate) fn events(id: MoveId) -> &'static Hooks {
    if struggle::is(id) {
        return &struggle::EVENTS;
    }
    match id.as_str() {
        "block" | "meanlook" => &meanlook::EVENTS,
        "aurawheel" => &aurawheel::EVENTS,
        "barbbarrage" | "venoshock" => &venoshock::EVENTS,
        "beatup" => &beatup::EVENTS,
        "comeuppance" | "metalburst" => &comeuppance::EVENTS,
        "counter" | "mirrorcoat" => &counter::EVENTS,
        "endeavor" => &endeavor::EVENTS,
        "expandingforce" => &expandingforce::EVENTS,
        "facade" => &facade::EVENTS,
        "fakeout" => &fakeout::FAKE_OUT_EVENTS,
        "fellstinger" => &fellstinger::EVENTS,
        "ficklebeam" => &ficklebeam::EVENTS,
        "firstimpression" => &fakeout::FIRST_IMPRESSION_EVENTS,
        "flyingpress" => &flyingpress::EVENTS,
        "freezedry" => &freezedry::EVENTS,
        "grassyglide" => &grassyglide::EVENTS,
        "gravapple" => &gravapple::EVENTS,
        "growth" => &growth::EVENTS,
        "icespinner" => &icespinner::EVENTS,
        "knockoff" => &knockoff::EVENTS,
        "lashout" => &lashout::EVENTS,
        "lastresort" => &lastresort::EVENTS,
        "mistyexplosion" => &mistyexplosion::EVENTS,
        "ragingbull" => &ragingbull::EVENTS,
        "shellsidearm" => &shellsidearm::EVENTS,
        "steelroller" => &steelroller::EVENTS,
        "switcheroo" | "trick" => &trick::EVENTS,
        "terrainpulse" => &terrainpulse::EVENTS,
        "weatherball" => &weatherball::EVENTS,
        "worryseed" => &worryseed::EVENTS,
        _ => &Hooks::NONE,
    }
}

/// Whether a ported move can go ahead once its targets are known, as Showdown's
/// `onPrepareHit`, called with its user, the move, which it may change for the rest of
/// its use, its target, if it has one, and which use of it this is in the turn. If not,
/// it fails.
pub(crate) type PrepareHit =
    fn(&mut Battle<'_>, PokemonId, &mut Usable, Option<PokemonId>, u8) -> Result<bool, StepError>;

/// A ported move's check that it can go ahead (`PrepareHit`), if it has one: Protect's
/// and Endure's, against the counter (`conditions/stall.rs`), and Fling's, which
/// needs an item to throw (`moves/fling.rs`).
pub(crate) fn prepare_hit(id: MoveId) -> Option<PrepareHit> {
    match id.as_str() {
        "endure" | "protect" => Some(|battle, user, usable, _, occurrence| {
            crate::conditions::stall_works(battle, user, usable.id, occurrence)
        }),
        "shellsidearm" => Some(shellsidearm::prepare_hit),
        "fling" => Some(fling::prepare_hit),
        _ => None,
    }
}

/// Who a move is aimed at when its user chooses it. Curse is a different move for
/// Ghost types, aimed at a foe, and in Champions at the user for anyone else.
pub(crate) fn target_type(
    battle_patch: &ps_data::Patch,
    pokemon: &Pokemon,
    id: MoveId,
) -> MoveTarget {
    if id.as_str() == "curse" && !pokemon.types().contains(&TypeName::Ghost) {
        return MoveTarget::Self_;
    }
    battle_patch.moves[id.as_str()].target
}

/// Whether a move aimed this way needs its target chosen in doubles, as Showdown's
/// `targetTypeChoices`.
pub(crate) const fn needs_target(target: MoveTarget) -> bool {
    matches!(
        target,
        MoveTarget::Normal
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
            | MoveTarget::AdjacentFoe
    )
}

/// Whether a user can aim a move this way at a position, as Showdown's `validTargetLoc`
/// in doubles and singles, where every position is next to every other. The position has
/// to be one the battle has.
pub(crate) fn valid_target(kind: MoveTarget, user: Position, target: Position) -> bool {
    let is_self = user == target;
    let is_foe = user.side != target.side;
    match kind {
        MoveTarget::RandomNormal | MoveTarget::Scripted | MoveTarget::Normal | MoveTarget::Any => {
            !is_self
        }
        MoveTarget::AdjacentAlly => !is_self && !is_foe,
        MoveTarget::AdjacentAllyOrSelf => !is_foe,
        MoveTarget::AdjacentFoe => is_foe,
        _ => false,
    }
}

/// The stat changes in a move's data, in the order Showdown makes them.
pub(crate) fn boosts(data: &Move) -> Vec<(BoostStat, i8)> {
    data.boosts
        .as_ref()
        .map(|table| changes(table, &ps_data::to_id(&data.name)))
        .unwrap_or_default()
}

/// The stat changes in a table from a move's data, in the order Showdown makes them:
/// the order its data lists them, which is Showdown's usual order unless the move is
/// in [`LISTED_ORDER`].
pub(crate) fn changes(table: &BoostsTable, id: &str) -> Vec<(BoostStat, i8)> {
    let stage = |stat| match stat {
        BoostStat::Atk => table.atk,
        BoostStat::Def => table.def,
        BoostStat::Spa => table.spa,
        BoostStat::Spd => table.spd,
        BoostStat::Spe => table.spe,
        BoostStat::Accuracy => table.accuracy,
        BoostStat::Evasion => table.evasion,
    };
    let order = LISTED_ORDER
        .iter()
        .find(|(listed, _)| *listed == id)
        .map_or(&crate::Boosts::STATS[..], |(_, order)| order);
    order
        .iter()
        .filter_map(|&stat| stage(stat).map(|change| (stat, change)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_orders_have_every_stat_the_data_has() {
        let patch = ps_data::latest();
        for (id, order) in LISTED_ORDER {
            let data = patch.moves[id];
            let table = data.boosts.as_ref().unwrap();
            let count = [
                table.atk,
                table.def,
                table.spa,
                table.spd,
                table.spe,
                table.accuracy,
                table.evasion,
            ]
            .iter()
            .flatten()
            .count();
            assert_eq!(boosts(data).len(), count, "{id}");
            assert_eq!(order.len(), count, "{id}");
        }
    }
}
