//! The switch request at the end of an action: one request for every Pokémon marked to
//! switch out (Showdown's `switchFlag`), and for fainted Pokémon to be replaced when
//! nothing is left of the turn, as Showdown's `runAction` makes it.
//!
//! A Pokémon is marked by its own move, as by U-turn (`self_switch.rs`), by an Eject
//! Button, or by Emergency Exit (`emergency_exit.rs`). Marks of Pokémon no longer on the
//! field, as one a Red Card dragged out (`drag.rs`), or out of HP, are dropped, and so are
//! those of a side with no one to bring in, unless reviving. Each Pokémon leaving with HP
//! gets Pursuit's chance, by sides then slots, which checks for waiting effects (`Update`)
//! though Champions has no Pursuit; Showdown skips it for Revival Blessing, whose user
//! doesn't leave, and for Baton Pass and Shed Tail. Then one request asks every player
//! with a slot to fill (`replacements.rs`), and the rest of the turn, if any, is kept in
//! the state (`RestOfTurn`).
//!
//! Fainted Pokémon are marked before this only when nothing is left of the turn, at its
//! end or after the replacements that end it (`faint.rs`). Champions' Emergency Exit,
//! unlike the main games', doesn't clear the other Pokémon's marks, so its holder leaves
//! in the same request as they're replaced.
//!
//! A side asked to fill more slots than it has Pokémon to bring in passes for the rest.
//! If one leaving has HP, it can be brought back in once it's gone, and Showdown then
//! asks again for the slots passed, before the effects of the one coming in
//! ([`passed`]): those effects wait in the state (`RestOfTurn::entering`) and run with
//! those of the Pokémon brought in by the next request (`replacements.rs`).
//!
//! A player who passed on Revival Blessing leaves its user marked
//! (`Battle::revival_passed`), so it's asked again whom to revive after each action
//! that follows, while the mark is on the user's slot ([`passed_revival`]). When
//! others leave after the same action, as after a foe's U-turn, the request asks for
//! that revival together with their switches (`RestOfTurn::reviving`), and
//! `replacements.rs` plays both. Not supported: asking for it together with another
//! revival, which Showdown plays, or with the user moved off its slot, as by Ally
//! Switch, where Showdown throws.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::RevivalBlessing;
use crate::self_switch::{passes, revival_blessing};
use crate::send_out::SwitchAction;
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::{MoveId, PokemonId, Position, SideId, Slot, StepError};

/// The action a switch request ends, which names the moment of the switches it asks for
/// (`replacements.rs`).
#[derive(Clone, Copy)]
pub(crate) enum Ending {
    /// The move action of the Pokémon at this position.
    Move(Position),
    /// A switch-in action, which ran the effects of the Pokémon at this position.
    SwitchIn(Position),
    /// The end of the turn.
    Turn,
}

/// At the end of an action, asks who replaces each Pokémon marked to switch out, and each
/// in `fainted`'s slots, keeping `queue`, what's left of the turn, if anything. Says
/// whether it asked: not if nobody marked is leaving, when `fainted` is left to the
/// caller. The marks are cleared either way.
///
/// # Errors
///
/// If an effect acting in Pursuit's chance returns one.
pub(crate) fn ask(
    battle: &mut Battle<'_>,
    fainted: Option<[[bool; 2]; 2]>,
    ending: Ending,
    queue: Option<TurnQueue>,
) -> Result<bool, StepError> {
    passed_revival(battle)?;
    let leaving = marked_leaving(battle);
    if leaving.is_empty() {
        battle.switching_out.clear();
        return Ok(false);
    }
    for &(_, _, by) in &leaving {
        let reviving = by == Some(revival_blessing());
        let passing = by.is_some_and(|by| passes(battle, by).is_some());
        if !reviving && !passing {
            battle.check_waiting()?;
        }
    }
    // Showdown builds the request from the marks as they are now, so it would include
    // one made during those checks, though no effect in Champions marks anyone then.
    let leaving = marked_leaving(battle);
    battle.switching_out.clear();
    if leaving.is_empty() {
        return Ok(false);
    }
    // A revival passed on is asked for again, alone or together with the others' switches.
    let reviver = battle
        .revival_passed
        .and_then(|user| leaving.iter().find(|&&(_, pokemon, _)| pokemon == user))
        .map(|&(position, _, _)| position);
    let others: Vec<_> = leaving
        .iter()
        .copied()
        .filter(|&(position, _, _)| Some(position) != reviver)
        .collect();
    if reviver.is_some() && !others.is_empty() {
        // Can't happen. Showdown marks fainted Pokémon to be replaced (`checkFainted`)
        // only once its queue is empty, so after the turn's `residual` action, which
        // ends Revival Blessing's mark on its user's slot (it lasts one turn). By then
        // `passed_revival` has forgotten the user, so no one here is reviving. Kept in
        // case that changes, rather than guessing at the order.
        if fainted.is_some_and(|slots| slots.iter().flatten().any(|&f| f)) {
            return Err(StepError::Unported(Cow::Borrowed(
                "a revival passed on with Revival Blessing asked for with fainted Pokémon to replace",
            )));
        }
        // Showdown plays this. A foe's own Revival Blessing after the pass marks its user
        // too, and one request asks both sides. Recording it shows `commitChoices`
        // sorting the two `revivalblessing` actions (order 6) by their users' Speed,
        // each revival in turn, and a Pokémon revived where it fainted queued to switch
        // back in at the end of the queue, after the end of the turn if no move is left,
        // in the order of the revivals. Porting it needs: reading both revivals from one
        // request; several Pokémon waiting in their slots to switch back in
        // (`Battle::inactive_in_slot` and `BattleState::off_field_in_slot` hold one);
        // both players passing, which leaves two users marked (`Battle::revival_passed`
        // holds one); and a name for a Speed tie between the two, which Showdown breaks
        // at random but the harness doesn't name yet, as its names for ties by action
        // order (`parity/harness/src/names.ts`) leave out order 6.
        if others
            .iter()
            .any(|&(_, _, by)| by == Some(revival_blessing()))
        {
            return Err(StepError::Unported(Cow::Borrowed(
                "both sides asked whom to revive with Revival Blessing at once",
            )));
        }
    }
    let mut slots = fainted.unwrap_or_default();
    for &(position, pokemon, _) in &leaving {
        let slot = match position.slot {
            Slot::A => 0,
            Slot::B => 1,
        };
        slots[pokemon.side.index()][slot] = true;
    }
    let (after, cause) = match ending {
        // Asked again for a revival passed on, alone, as after Revival Blessing's own
        // action.
        _ if others.is_empty() => (
            reviver.expect("someone is leaving"),
            SwitchCause::Move(revival_blessing()),
        ),
        // The line for one coming in names the move that switched out the Pokémon whose
        // action it was, if it's leaving by its own move.
        Ending::Move(after) => {
            let by = others
                .iter()
                .find(|&&(position, _, _)| position == after)
                .and_then(|&(_, _, by)| by);
            (after, by.map_or(SwitchCause::Action, SwitchCause::Move))
        }
        Ending::SwitchIn(after) => (after, SwitchCause::ExitOnSwitchIn),
        Ending::Turn => (others[0].0, SwitchCause::ExitAtEnd),
    };
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        turn_ended: queue.is_none(),
        queue: queue.unwrap_or_default(),
        after,
        cause,
        entering: Vec::new(),
        reviving: reviver.filter(|_| !others.is_empty()),
    });
    Ok(true)
}

/// Marks again the Pokémon whose player passed on Revival Blessing, as Showdown keeps its
/// `switchFlag`, while it's on the field with HP and its slot keeps the mark the move put
/// there. Otherwise it's forgotten: Showdown's `faint` clears the flag, and `runAction`
/// clears it once the slot's mark is gone, with no one to bring in.
///
/// # Errors
///
/// If the user has moved off its marked slot, where Showdown throws.
fn passed_revival(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let Some(user) = battle.revival_passed else {
        return Ok(());
    };
    let marked = |position: Position| {
        battle
            .state
            .side(position.side)
            .slot_conditions(position.slot)
            .get::<RevivalBlessing>()
            .is_some()
    };
    let on_field = battle
        .state
        .position(user)
        .filter(|_| battle.state.pokemon(user).hp() > 0);
    if on_field.is_some_and(marked) {
        battle.mark_switching_out(user, Some(revival_blessing()));
        return Ok(());
    }
    let moved = on_field.is_some()
        && battle
            .state
            .slots()
            .iter()
            .any(|&slot| marked(Position::new(user.side, slot)));
    // Showdown can't go on from here. Its user moved off the marked slot, as when a foe's
    // Instruct makes its partner use Ally Switch again after the pass (Pawmot can't learn
    // Ally Switch, whose priority puts it before Revival Blessing otherwise). `runAction`
    // clears the user's `switchFlag`, since its slot has no mark and the side no one to
    // bring in, but still makes a switch request because the partner's slot has the mark,
    // and `makeRequest` throws "Choices are done immediately after a request" when no
    // one is asked anything. A foe asked for a switch by that same action would avoid it,
    // but none of the actions that can move the user also mark a foe.
    if moved {
        return Err(StepError::Unported(Cow::Borrowed(
            "a Pokémon that passed on Revival Blessing moved off its slot, where Showdown throws",
        )));
    }
    battle.revival_passed = None;
    Ok(())
}

/// The Pokémon marked to switch out that will: those still on the field with HP and,
/// unless reviving, someone to bring in. They're in Showdown's order, by sides then
/// slots, each with its position and the move that marked it, if any.
fn marked_leaving(battle: &Battle<'_>) -> Vec<(Position, PokemonId, Option<MoveId>)> {
    let mut leaving: Vec<_> = battle
        .switching_out
        .iter()
        .filter_map(|&(pokemon, by)| {
            let position = battle.state.position(pokemon)?;
            let reviving = by == Some(revival_blessing());
            let able = battle.state.pokemon(pokemon).hp() > 0
                && (reviving || battle.can_bring_in(pokemon.side));
            able.then_some((position, pokemon, by))
        })
        .collect();
    leaving.sort_by_key(|&(position, _, _)| position);
    leaving
}

/// The slots to ask about again once the replacements in `switches` are made, if any:
/// those a side passed for, as asked in `slots`, while a Pokémon with HP leaves another,
/// as when two Emergency Exit holders leave with one Pokémon to bring in. Showdown keeps
/// the mark of the Pokémon that stayed, or of the fainted one, and once the switches are
/// made the side has someone to bring in again, the Pokémon just switched out, so it asks
/// again, before the effects of those coming in. The Pokémon that stayed had Pursuit's
/// chance when it was first marked, and doesn't get it again.
pub(crate) fn passed(
    battle: &Battle<'_>,
    slots: [[bool; 2]; 2],
    switches: &[SwitchAction],
) -> Option<[[bool; 2]; 2]> {
    let mut again = [[false; 2]; 2];
    for side in SideId::ALL {
        let ours = || switches.iter().filter(|switch| switch.user.side == side);
        if !ours().any(|switch| battle.state.pokemon(switch.user).hp() > 0) {
            continue;
        }
        for (i, &slot) in battle.state.slots().iter().enumerate() {
            let position = Position::new(side, slot);
            let filled = ours().any(|switch| battle.state.position(switch.user) == Some(position));
            again[side.index()][i] = slots[side.index()][i] && !filled;
        }
    }
    again.iter().flatten().any(|&flag| flag).then_some(again)
}
