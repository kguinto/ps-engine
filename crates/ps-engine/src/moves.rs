//! What the engine knows about moves: who they can be aimed at, and which it can use.
//!
//! Most status moves have no code of their own in Showdown: what they do is all in their
//! data, such as Swords Dance's `boosts` or Recover's `heal`. The engine uses any of
//! those whose data asks only for what it has: raising and lowering stats, healing the
//! user, giving a status, as Thunder Wave, Toxic and Spore do, confusing the target, as
//! Confuse Ray does, and forcing the target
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
//! action, as Round does, or add one, as Instruct does (`prioritized.rs`), send one to the
//! back of the turn, as Quash does (`quashed.rs`), read a target's move still to come, as
//! Sucker Punch does (`queued_move.rs`), draw foes' moves to its user, as Follow Me does
//! (`move_drawing.rs`), swap its user with its partner, as Ally Switch does
//! (`swap_position.rs`), and be usable while asleep, as Snore is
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
//! of a later turn (`moves/futuresight.rs`). A ported move's handlers for other moments,
//! such as its own immunity check or what it does after it's used, are looked up in
//! `moves/own_events.rs`. Anything else stops the battle with an error naming it when
//! it's used.

mod acrobatics;
mod acupressure;
mod afteryou;
mod aim;
mod alluringvoice;
pub(crate) mod allyswitch;
pub(crate) mod aquaring;
mod assurance;
mod attack_hooks;
pub(crate) mod attract;
mod aurawheel;
pub(crate) mod auroraveil;
mod avalanche;
pub(crate) mod banefulbunker;
mod batonpass;
pub(crate) mod beakblast;
mod beatup;
mod belch;
pub(crate) mod bellydrum;
mod blizzard;
pub(crate) mod brickbreak;
mod bugbite;
mod burnup;
mod ceaselessedge;
pub(crate) mod charge;
pub(crate) mod chillyreception;
mod clangoroussoul;
mod clearsmog;
pub(crate) mod comeuppance;
mod conversion;
mod conversion2;
mod copycat;
mod corrosivegas;
pub(crate) mod counter;
mod courtchange;
mod crushgrip;
pub(crate) mod curse;
mod defog;
pub(crate) mod destinybond;
mod direclaw;
pub(crate) mod disable;
mod doodle;
pub(crate) mod dragoncheer;
mod dragonenergy;
mod eeriespell;
pub(crate) mod electrify;
mod electroball;
pub(crate) mod encore;
mod endeavor;
pub(crate) mod endure;
mod entrainment;
mod expandingforce;
pub(crate) mod facade;
pub(crate) mod fairylock;
mod fakeout;
mod fellstinger;
mod ficklebeam;
mod finalgambit;
mod flail;
pub(crate) mod fling;
mod flyingpress;
pub(crate) mod focusenergy;
pub(crate) mod focuspunch;
pub(crate) mod followme;
mod freezedry;
pub(crate) mod futuresight;
pub(crate) mod gastroacid;
pub(crate) mod glaiverush;
mod grassyglide;
mod gravapple;
pub(crate) mod gravity;
mod growth;
mod gyroball;
mod hazard_clearing;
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
mod jawlock;
pub(crate) mod kingsshield;
pub(crate) mod knockoff;
mod lashout;
mod lastresort;
mod lastrespects;
pub(crate) mod leechseed;
pub(crate) mod lightscreen;
mod listed_boosts;
pub(crate) mod lockon;
mod lowkick;
pub(crate) mod magicroom;
mod magneticflux;
pub(crate) mod magnetrise;
mod meanlook;
pub(crate) mod minimize;
mod mistyexplosion;
mod moonlight;
pub(crate) mod noretreat;
pub(crate) mod octolock;
mod orderup;
mod own_events;
mod painsplit;
mod partingshot;
mod payback;
pub(crate) mod perishsong;
mod pollenpuff;
mod poltergeist;
pub(crate) mod powertrick;
pub(crate) mod protect;
mod psychup;
mod quash;
pub(crate) mod quickguard;
mod ragefist;
mod ragingbull;
mod rampage;
mod rapidspin;
mod recycle;
pub(crate) mod reflect;
mod reflecttype;
mod rest;
pub(crate) mod revivalblessing;
mod risingvoltage;
mod roleplay;
pub(crate) mod roost;
mod round;
pub(crate) mod safeguard;
pub(crate) mod saltcure;
mod shedtail;
mod shellsidearm;
mod side_condition;
pub(crate) mod side_guard;
mod simplebeam;
mod skillswap;
mod sleeptalk;
pub(crate) mod smackdown;
mod snore;
mod soak;
mod solarbeam;
pub(crate) mod sparklingaria;
pub(crate) mod spikes;
pub(crate) mod spikyshield;
mod spiritshackle;
mod spite;
mod spitup;
mod stageswap;
mod statsplit;
pub(crate) mod stealthrock;
pub(crate) mod steelbeam;
mod steelroller;
pub(crate) mod stickyweb;
pub(crate) mod stockpile;
mod stompingtantrum;
mod storedpower;
mod strengthsap;
pub(crate) mod struggle;
mod stuffcheeks;
pub(crate) mod substitute;
mod suckerpunch;
mod superfang;
mod swallow;
pub(crate) mod syrupbomb;
pub(crate) mod tailwind;
pub(crate) mod taunt;
mod teatime;
mod terrain;
mod terrainpulse;
pub(crate) mod thief;
pub(crate) mod throatchop;
mod thunder;
mod tidyup;
mod topsyturvy;
pub(crate) mod torment;
pub(crate) mod toxicspikes;
mod transform;
mod triattack;
mod trick;
mod trickortreat;
pub(crate) mod trickroom;
mod tripleaxel;
pub(crate) mod uproar;
mod usable;
mod venoshock;
mod watershuriken;
mod weather;
mod weatherball;
pub(crate) mod wideguard;
pub(crate) mod wish;
pub(crate) mod wonderroom;
mod worryseed;
pub(crate) mod yawn;

pub(crate) use aim::{needs_target, offered_target_type, target_type, valid_target};
use attack_hooks::attack_hooks;
pub(crate) use attack_hooks::{AttackHooks, Instead};
pub(crate) use listed_boosts::{boosts, changes};
pub(crate) use own_events::{Charge, charge, events, prepare_hit, stopped_by_own_check};
pub(crate) use protect::HitProtect;
pub(crate) use usable::{IgnoredImmunity, Usable, in_use, partially_traps, usable};

use crate::battle::Battle;
use crate::status_guards::Refusal;
use crate::{MoveId, PokemonId, StepError};

/// What a ported move does beyond its data, each called with its user and target.
#[derive(Clone, Copy)]
pub(crate) struct MoveHooks {
    /// Whether it can be used at all, as Showdown's `onTry`, called with its user once
    /// the log says it was used: `None` if it can, or how it failed, having said why.
    /// Failing loudly writes `-fail` and marks the move `[still]`.
    pub try_use: Option<fn(&mut Battle<'_>, PokemonId) -> Option<Refusal>>,
    /// Whether it can hit, as Showdown's `onTryHit`. If not, the move fails.
    pub try_hit: Option<OwnTryHit>,
    /// What it does on hitting, as Showdown's `onHit` or the condition it starts. It
    /// says whether it did anything, or how it failed.
    pub hit: fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<HitOutcome, StepError>,
}

/// What a ported status move's own code did at a target: what Showdown's `onHit`, or
/// `addVolatile` for the condition the move starts, gives back.
///
/// Either failure makes the move fail at that target, as Showdown's `runMoveEffects`
/// turns `null` into `false` for the target's result: the move isn't counted as hitting
/// it, and fails for Stomping Tantrum if it did nothing anywhere (`move_result.rs`). The
/// two differ only in whether the move then says it failed (`status_move.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HitOutcome {
    /// It did something: `true`, which counts whatever else the move did.
    Did,
    /// It gave back nothing: `undefined`, which leaves the result to what else the move
    /// did, such as raising stats, and counts as having done something if it did
    /// nothing else.
    Nothing,
    /// It did nothing, and said why, but isn't a failure: `NOT_FAIL`, as Heal Pulse
    /// at full HP. It counts as having done something for whether the move worked, but
    /// the target keeps no record of the move (`attacked_by.rs`), as Showdown's
    /// `spreadMoveHit` drops a target whose result is falsy.
    NotFail,
    /// It did nothing, and said why, or there's nothing to say: `null`, as when an
    /// ability refuses the condition the move would start, as Vital Spirit refuses
    /// Yawn's, or when the move has written its own failure.
    Quiet,
    /// It did nothing, and the move says it failed, with `-fail` and `[still]`, unless
    /// it did something at another target: `false`.
    Failed,
}

impl From<bool> for HitOutcome {
    /// The result of code that either did something or failed loudly: Showdown's `true`
    /// or `false`.
    fn from(did: bool) -> Self {
        if did { Self::Did } else { Self::Failed }
    }
}

impl From<Refusal> for HitOutcome {
    /// What the move did when an effect refused the condition it starts: Showdown's
    /// `addVolatile` gives back the refusal, `false` or `null`.
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Loud => Self::Failed,
            Refusal::Quiet => Self::Quiet,
        }
    }
}

/// A ported status move's own check that it can hit, Showdown's `onTryHit`, called with
/// its user and first target. Whichever way it says no, the move failed, as Showdown's
/// `spreadMoveHit` gives `false` for any falsy answer (`move_result.rs`).
#[derive(Clone, Copy)]
pub(crate) enum OwnTryHit {
    /// A check that only looks, and fails the move loudly if it says no: Showdown's
    /// `false`, so `-fail` and `[still]`.
    Check(fn(&Battle<'_>, PokemonId, PokemonId) -> bool),
    /// A check that can change things or say why the move fails itself: `None` if the
    /// move hits, or how it failed. Failing quietly is Showdown's `null` or `NOT_FAIL`,
    /// as a second Substitute's, which add nothing more. Failing loudly is Showdown's
    /// `false`, and [`status_move::run`](crate::status_move::run) then writes `-fail` and
    /// `[still]`, as for a [`Check`](Self::Check) that says no. That's allowed, but no
    /// move uses it yet: each that has this check writes its own line and fails quietly.
    Act(fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<Option<Refusal>, StepError>),
}

/// What a ported move does beyond its data, or `None` if it has no code in Showdown.
#[expect(
    clippy::too_many_lines,
    reason = "a lookup table with one line per ported move, not logic"
)]
fn hooks(id: MoveId) -> Option<MoveHooks> {
    Some(match id.as_str() {
        "acupressure" => acupressure::HOOKS,
        "afteryou" => afteryou::HOOKS,
        "allyswitch" => allyswitch::HOOKS,
        "aquaring" => aquaring::HOOKS,
        "attract" => attract::HOOKS,
        "auroraveil" => auroraveil::HOOKS,
        "banefulbunker" => banefulbunker::HOOKS,
        "batonpass" => batonpass::HOOKS,
        "bellydrum" => bellydrum::HOOKS,
        "charge" => charge::HOOKS,
        "curse" => curse::HOOKS,
        "defog" => defog::HOOKS,
        "destinybond" => destinybond::HOOKS,
        "disable" => disable::HOOKS,
        "electrify" => electrify::HOOKS,
        "encore" => encore::HOOKS,
        "doodle" => doodle::HOOKS,
        "dragoncheer" => dragoncheer::HOOKS,
        "endure" => endure::HOOKS,
        "focusenergy" => focusenergy::HOOKS,
        "followme" => followme::FOLLOW_ME,
        "entrainment" => entrainment::HOOKS,
        "gastroacid" => gastroacid::HOOKS,
        "fairylock" => fairylock::HOOKS,
        "gravity" => gravity::HOOKS,
        "chillyreception" => chillyreception::HOOKS,
        "conversion" => conversion::HOOKS,
        "conversion2" => conversion2::HOOKS,
        "copycat" => copycat::HOOKS,
        "corrosivegas" => corrosivegas::HOOKS,
        "growth" => growth::HOOKS,
        "haze" => haze::HOOKS,
        "courtchange" => courtchange::HOOKS,
        "healbell" => healbell::HOOKS,
        "healingwish" => healingwish::HOOKS,
        "healpulse" => healpulse::HOOKS,
        "helpinghand" => helpinghand::HOOKS,
        "imprison" => imprison::HOOKS,
        "ingrain" => ingrain::HOOKS,
        "instruct" => instruct::HOOKS,
        "kingsshield" => kingsshield::HOOKS,
        "forestscurse" => trickortreat::FORESTS_CURSE,
        "lightscreen" => lightscreen::HOOKS,
        "magicpowder" => soak::MAGIC_POWDER,
        "lockon" => lockon::HOOKS,
        "minimize" => minimize::HOOKS,
        "magicroom" => magicroom::HOOKS,
        "magnetrise" => magnetrise::HOOKS,
        "block" | "meanlook" => meanlook::HOOKS,
        "noretreat" => noretreat::HOOKS,
        "octolock" => octolock::HOOKS,
        "clangoroussoul" => clangoroussoul::HOOKS,
        "moonlight" => moonlight::MOONLIGHT,
        "morningsun" => moonlight::MORNING_SUN,
        "painsplit" => painsplit::HOOKS,
        "partingshot" => partingshot::HOOKS,
        "perishsong" => perishsong::HOOKS,
        "powertrick" => powertrick::HOOKS,
        "detect" | "protect" => protect::HOOKS,
        "recycle" => recycle::HOOKS,
        "reflect" => reflect::HOOKS,
        "reflecttype" => reflecttype::HOOKS,
        "ragepowder" => followme::RAGE_POWDER,
        "rest" => rest::HOOKS,
        "revivalblessing" => revivalblessing::HOOKS,
        "roleplay" => roleplay::HOOKS,
        "safeguard" => safeguard::HOOKS,
        "shedtail" => shedtail::HOOKS,
        "simplebeam" => simplebeam::HOOKS,
        "skillswap" => skillswap::HOOKS,
        "sleeptalk" => sleeptalk::HOOKS,
        "soak" => soak::SOAK,
        "spikyshield" => spikyshield::HOOKS,
        "spite" => spite::HOOKS,
        "spikes" => spikes::HOOKS,
        "stealthrock" => stealthrock::HOOKS,
        "stickyweb" => stickyweb::HOOKS,
        "stuffcheeks" => stuffcheeks::HOOKS,
        "substitute" => substitute::HOOKS,
        "synthesis" => moonlight::SYNTHESIS,
        "tailwind" => tailwind::HOOKS,
        "taunt" => taunt::HOOKS,
        "teatime" => teatime::HOOKS,
        "tidyup" => tidyup::HOOKS,
        "torment" => torment::HOOKS,
        "toxicspikes" => toxicspikes::HOOKS,
        "transform" => transform::HOOKS,
        "trick" => trick::TRICK,
        "switcheroo" => trick::SWITCHEROO,
        "trickroom" => trickroom::HOOKS,
        "trickortreat" => trickortreat::TRICK_OR_TREAT,
        "electricterrain" => terrain::ELECTRIC,
        "grassyterrain" => terrain::GRASSY,
        "guardsplit" => statsplit::GUARD_SPLIT,
        "guardswap" => stageswap::GUARD_SWAP,
        "magneticflux" => magneticflux::HOOKS,
        "mistyterrain" => terrain::MISTY,
        "powersplit" => statsplit::POWER_SPLIT,
        "powerswap" => stageswap::POWER_SWAP,
        "psychicterrain" => terrain::PSYCHIC,
        "psychup" => psychup::HOOKS,
        "quash" => quash::HOOKS,
        "roost" => roost::HOOKS,
        "quickguard" => quickguard::HOOKS,
        "wideguard" => wideguard::HOOKS,
        "raindance" => weather::RAIN_DANCE,
        "sunnyday" => weather::SUNNY_DAY,
        "sandstorm" => weather::SANDSTORM,
        "snowscape" => weather::SNOWSCAPE,
        "speedswap" => statsplit::SPEED_SWAP,
        "strengthsap" => strengthsap::HOOKS,
        "topsyturvy" => topsyturvy::HOOKS,
        "wonderroom" => wonderroom::HOOKS,
        "wish" => wish::HOOKS,
        "worryseed" => worryseed::HOOKS,
        "yawn" => yawn::HOOKS,
        "leechseed" => leechseed::HOOKS,
        "stockpile" => stockpile::HOOKS,
        "swallow" => swallow::HOOKS,
        _ => return None,
    })
}

/// Whether the engine has a move that Showdown has code for (`porting.rs`).
pub(crate) fn is_ported(id: MoveId) -> bool {
    hooks(id).is_some() || attack_hooks(id).is_some()
}
