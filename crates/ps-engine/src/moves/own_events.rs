//! A move's own handlers outside its hit: its hook table for the moments the event runner
//! runs ([`events`]), what it does before any move is used in the turn ([`charge`]), and
//! its own check as its user goes to use it ([`stopped_by_own_check`]), and its own check as it
//! gets ready to hit ([`prepare_hit`]). Each maps a move to what its
//! file under `moves/` gives, if it has one.

use super::{
    Usable, allyswitch, aurawheel, beakblast, beatup, ceaselessedge, chillyreception, comeuppance,
    counter, destinybond, endeavor, expandingforce, facade, fakeout, fellstinger, ficklebeam,
    fling, flyingpress, focuspunch, freezedry, grassyglide, gravapple, growth, icespinner,
    knockoff, lashout, lastresort, leechseed, meanlook, mistyexplosion, orderup, ragingbull,
    rapidspin, shellsidearm, solarbeam, sparklingaria, spitup, steelbeam, steelroller, struggle,
    terrainpulse, trick, venoshock, weatherball, worryseed,
};
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::{MoveId, PokemonId, StepError};

/// What a move does before any move is used in the turn, called with its user.
pub(crate) type Charge = fn(&mut Battle<'_>, PokemonId);

/// What a ported move does before any move is used in the turn, as Showdown's
/// `priorityChargeCallback` (`priority_charge.rs`), called with its user.
pub(crate) fn charge(id: MoveId) -> Option<Charge> {
    match id.as_str() {
        "beakblast" => Some(beakblast::charge),
        "chillyreception" => Some(chillyreception::charge),
        "focuspunch" => Some(focuspunch::charge),
        _ => None,
    }
}

/// Whether a ported move's own check as its user goes to use it, once nothing else has
/// stopped it, stops it, having said why: Showdown's `beforeMoveCallback`, which only
/// Focus Punch has in Champions.
pub(crate) fn stopped_by_own_check(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    match id.as_str() {
        "focuspunch" => focuspunch::lost_focus(battle, user),
        _ => false,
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
        "octolock" => &super::octolock::EVENTS,
        "attract" => &super::attract::MOVE_EVENTS,
        "aurawheel" => &aurawheel::EVENTS,
        "barbbarrage" | "venoshock" => &venoshock::EVENTS,
        "beakblast" => &beakblast::MOVE_EVENTS,
        "beatup" => &beatup::EVENTS,
        "comeuppance" | "metalburst" => &comeuppance::EVENTS,
        "counter" | "mirrorcoat" => &counter::EVENTS,
        "curse" => &super::curse::EVENTS,
        "destinybond" => &destinybond::EVENTS,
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
        "ceaselessedge" | "stoneaxe" => &ceaselessedge::EVENTS,
        "icespinner" => &icespinner::EVENTS,
        "knockoff" => &knockoff::EVENTS,
        "mortalspin" | "rapidspin" => &rapidspin::EVENTS,
        "lashout" => &lashout::EVENTS,
        "lastresort" => &lastresort::EVENTS,
        "leechseed" => &leechseed::EVENTS,
        "mistyexplosion" => &mistyexplosion::EVENTS,
        "orderup" => &orderup::EVENTS,
        "ragingbull" => &ragingbull::EVENTS,
        "shellsidearm" => &shellsidearm::EVENTS,
        "solarbeam" | "solarblade" => &solarbeam::EVENTS,
        "sparklingaria" => &sparklingaria::EVENTS,
        "spitup" => &spitup::EVENTS,
        "steelbeam" => &steelbeam::EVENTS,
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

/// A ported move's check that it can go ahead (`PrepareHit`), if it has one: those of
/// Protect, its copies and Endure, against the counter (`conditions/stall.rs`), Ally
/// Switch's, against a counter of its own (`moves/allyswitch.rs`), Shell Side Arm's,
/// which marks its line with its category (`moves/shellsidearm.rs`), Destiny Bond's,
/// which fails if its user still has the condition (`moves/destinybond.rs`), and
/// Fling's, which needs an item to throw (`moves/fling.rs`).
pub(crate) fn prepare_hit(id: MoveId) -> Option<PrepareHit> {
    match id.as_str() {
        "banefulbunker" | "detect" | "endure" | "kingsshield" | "protect" | "spikyshield" => {
            Some(|battle, user, usable, _, occurrence| {
                crate::conditions::stall_works(battle, user, usable.id, occurrence)
            })
        }
        "destinybond" => Some(destinybond::prepare_hit),
        "shellsidearm" => Some(shellsidearm::prepare_hit),
        "allyswitch" => Some(allyswitch::prepare_hit),
        "fling" => Some(fling::prepare_hit),
        _ => None,
    }
}
