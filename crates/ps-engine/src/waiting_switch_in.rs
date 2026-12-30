//! The effects of coming in of Pokémon that came in partway through the turn, while a
//! move moved up is still to come: they wait for it.
//!
//! After a switch asked for partway through the turn, Showdown's `switchIn` queues the
//! newcomers' `runSwitch` action (order 101) with `insertChoice`, which puts it behind a
//! move moved up (order 3, from `prioritizeAction`) that the switch request stopped in
//! front of. So that move goes first, at the newcomer, before its Intimidate or the
//! entry hazards on its side act, and their effects run once it's over, before the next
//! move (`sim/battle-queue.ts`, `sim/battle-actions.ts`; the same in every patch's
//! build). A move it moves up in turn, as one Round moving up the next, also goes
//! before them. `replacements.rs` keeps them here instead of running them, and
//! `turn.rs` runs them before the next action that isn't a move moved up.
//!
//! Only Round reaches this, from 2026.9.9, whose regulations have Eject Button and
//! Golisopod's Emergency Exit: the switch has to be asked for in the action that moved
//! the move up, since a move moved up goes next. After You and Instruct are status
//! moves, which neither set off an Eject Button nor do damage for Emergency Exit, and
//! Eject Pack isn't in any regulation. A Round moves up only another Round.
//!
//! A revival with Revival Blessing, or a pass on it, can also come while they wait: a
//! player who passed on it earlier in the turn is asked again in the switch request, as
//! when Golisopod's Life Orb takes it to half HP after its Round moved up its partner's,
//! and Emergency Exit asks for a switch, or alone, after the Round that moved the other
//! up. Showdown's newcomer comes in, then the revival, and the newcomers' effects still
//! wait behind the Round (`revival.rs`). A Pokémon revived where it fainted is sorted
//! against the Round (`switch_back.rs`). A pass is no action, so the Round goes
//! next, and the player is asked again after it, with the effects still waiting, which
//! the state keeps for that request (`RestOfTurn::entering`).
//!
//! While the effects wait, the engine refuses with `Unported`:
//! - any other switch request, as from the Round moved up hitting Golisopod: Showdown's
//!   next `runSwitch` would gather the newcomers of both switches;
//! - a Pokémon forced out, as by the newcomer's Red Card: Showdown runs `runSwitch` for
//!   the one dragged in inside the move, and it gathers the waiting one;
//! - a newcomer that fainted or left before its effects run;
//! - a Pokémon with Commander on the field, which waits for `runSwitch` only while it's
//!   next in the queue, not behind a move.
//!
//! Apart from that request, nothing stops the turn while they wait, so they aren't kept
//! in saved state otherwise: the step that brought the Pokémon in runs their effects.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::state::{RestOfTurn, TurnQueue};
use crate::use_move::MoveAction;
use crate::{PokemonId, StepError, emergency_exit, revival, switch_in, turn};

/// Whether the effects of `entering`, which have just come in partway through the turn,
/// wait behind a move moved up in `rest`, what's left of the turn. If so, they're kept
/// in [`Battle::switch_ins_waiting`] for [`run_due`].
///
/// # Errors
///
/// `Unported` for a case the module doc lists.
pub(crate) fn defer(
    battle: &mut Battle<'_>,
    rest: Option<&RestOfTurn>,
    entering: &[PokemonId],
) -> Result<bool, StepError> {
    let Some(rest) = rest else {
        return Ok(false);
    };
    if rest.turn_ended || !turn::moved_up_to_come(&rest.queue.moves) {
        return Ok(false);
    }
    // Nothing reaches this: a revived Pokémon always switches back in before effects
    // wait here. One revived behind a move moved up switches back in before the waiting
    // effects run, whichever of it and that move goes first (`switch_back.rs` sorts the
    // two by priority, then Speed, then a tie), and one that waits through a switch
    // request does so only with no move moved up to come (`revival.rs`), which returned
    // above. A switch request made by the move moved up while it waits behind that move
    // never reaches this either: `switch_back::play_behind` refuses it with `Unported`
    // when the moves stop for it.
    if !battle.inactive_in_slot.is_empty() {
        return Err(unported(
            "a Pokémon revived with Revival Blessing waiting to switch back in",
        ));
    }
    keep(battle, entering)?;
    Ok(true)
}

/// Keeps the effects of `entering`, which have just come in, waiting behind a move moved
/// up still to come, with those of any already waiting, as Showdown's `runSwitch` actions
/// wait in its queue: for newcomers before a revival or a pass on it (`revival.rs`), and
/// for a Pokémon revived where it fainted that switches back in ahead of the move
/// (`switch_back.rs`).
///
/// # Errors
///
/// `Unported` with a Pokémon with Commander on the field, as the module doc says.
pub(crate) fn keep(battle: &mut Battle<'_>, entering: &[PokemonId]) -> Result<(), StepError> {
    if entering.is_empty() {
        return Ok(());
    }
    let commander = battle
        .state
        .active()
        .into_iter()
        .any(|(_, id)| battle.state.pokemon(id).ability().as_str() == "commander");
    if commander {
        return Err(unported("a Pokémon with Commander on the field"));
    }
    battle.switch_ins_waiting.extend_from_slice(entering);
    Ok(())
}

/// Before the next action of the turn, `actions` being the moves still to come: runs
/// the waiting effects once no move moved up is still to come, then asks for a switch
/// if one of them marked a Pokémon to switch out, as Emergency Exit does. Says whether
/// they ran, and if so whether the turn stopped there, for the battle's end or a
/// switch request.
///
/// # Errors
///
/// `Unported` for a newcomer that fainted or left, or if a handler returns an error.
pub(crate) fn run_due(
    battle: &mut Battle<'_>,
    actions: &[(MoveAction, i8)],
) -> Result<Option<bool>, StepError> {
    if battle.switch_ins_waiting.is_empty() || turn::moved_up_to_come(actions) {
        return Ok(None);
    }
    let entering = std::mem::take(&mut battle.switch_ins_waiting);
    let gone = entering
        .iter()
        .any(|&id| battle.state.pokemon(id).hp() == 0 || battle.state.position(id).is_none());
    if gone {
        return Err(unported("a Pokémon that fainted or left before them"));
    }
    // Showdown takes the HP for Emergency Exit as the `runSwitch` action starts, so
    // after the move moved up.
    let before: Vec<(PokemonId, u16)> = entering
        .iter()
        .map(|&id| (id, battle.state.pokemon(id).hp()))
        .collect();
    switch_in::run(battle, &entering)?;
    if battle.state.ended() {
        return Ok(Some(true));
    }
    battle.resolve_faints(true, true)?;
    if battle.state.ended() {
        return Ok(Some(true));
    }
    let queue = TurnQueue {
        moves: actions.to_vec(),
        ..TurnQueue::default()
    };
    let asked = emergency_exit::after_switch_in(battle, &before, Some(queue), None)?;
    Ok(Some(asked))
}

/// After the action of a move moved up, before Pokémon it forced out are dragged out:
/// refuses if any is to be while effects wait.
///
/// # Errors
///
/// `Unported` if so.
pub(crate) fn no_drag(battle: &Battle<'_>) -> Result<(), StepError> {
    if battle.switch_ins_waiting.is_empty() || battle.forced_out.is_empty() {
        return Ok(());
    }
    Err(unported("a Pokémon forced out"))
}

/// Once the action of a move moved up has asked for a switch: if effects wait, keeps
/// them in the state for a player who passed on Revival Blessing and is asked again,
/// alone, whom to revive, as Showdown's `runSwitch` stays in its queue through the
/// request (`RestOfTurn::entering`), and refuses any other request.
///
/// # Errors
///
/// `Unported` for any other request.
pub(crate) fn through_request(battle: &mut Battle<'_>) -> Result<(), StepError> {
    if battle.switch_ins_waiting.is_empty() {
        return Ok(());
    }
    if !revival::waiting(battle) {
        return Err(unported("a switch request"));
    }
    let entering = std::mem::take(&mut battle.switch_ins_waiting);
    let rest = battle
        .state
        .rest_of_turn
        .as_mut()
        .expect("the turn waits for Revival Blessing");
    rest.entering.extend(entering);
    Ok(())
}

fn unported(what: &str) -> StepError {
    StepError::Unported(Cow::Owned(format!(
        "the effects of a Pokémon that came in partway through the turn waiting behind a move moved up, with {what}"
    )))
}
