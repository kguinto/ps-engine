//! The switch request at the end of an action: one request for every Pokémon marked to
//! switch out (Showdown's `switchFlag`), and for fainted Pokémon to be replaced when
//! nothing is left of the turn, as Showdown's `runAction` makes it.
//!
//! A Pokémon is marked by its own move, as by U-turn (`self_switch.rs`), by an Eject
//! Button, or by Emergency Exit (`emergency_exit.rs`). Marks of Pokémon no longer on the
//! field, as one a Red Card dragged out (`drag.rs`), or out of HP, are dropped, and so are
//! those of a side with no one to bring in, unless reviving. Each Pokémon leaving with HP
//! gets Pursuit's chance, by sides then slots, though Champions has no Pursuit. From
//! patch 2026.9.9, that chance checks for waiting effects (`Update`); before it,
//! Showdown's chance had no check. Showdown skips the chance for Revival Blessing, whose
//! user doesn't leave, and for Baton Pass and Shed Tail. Then one request asks every
//! player with a slot to fill (`replacements.rs`), and the rest of the turn, if any, is
//! kept in the state (`RestOfTurn`).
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
//! `replacements.rs` plays both. After a foe's own Revival Blessing, it asks both
//! sides whom to revive (`both_revivals.rs`), and if both pass, both are asked again,
//! alone, after each action that follows (`RestOfTurn::reviving_too`). Not supported:
//! asking for it together with the partner's revival, both passed revivals together
//! with switches, or with the user moved off its slot, as by Ally Switch, where
//! Showdown throws.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::RevivalBlessing;
use crate::self_switch::{passes, revival_blessing};
use crate::send_out::SwitchAction;
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::{MoveId, PatchId, PokemonId, Position, SideId, Slot, StepError};

/// The first patch whose Showdown checks for waiting effects after Pursuit's chance for a
/// Pokémon marked to leave (`runPursuitActivation`). Before it, `runAction` gave that
/// chance with only Pursuit's event (`BeforeSwitchOut`) and no check.
const CHECKED_AFTER_PURSUIT_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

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
        if !reviving && !passing && battle.state.patch() >= CHECKED_AFTER_PURSUIT_FROM {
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
    let revivers: Vec<Position> = leaving
        .iter()
        .filter(|&&(_, pokemon, _)| battle.revival_passed.contains(&pokemon))
        .map(|&(position, _, _)| position)
        .collect();
    let others: Vec<_> = leaving
        .iter()
        .copied()
        .filter(|&(position, _, _)| !revivers.contains(&position))
        .collect();
    if let &[reviving, reviving_too] = revivers.as_slice() {
        both_passed(battle, reviving, reviving_too, &others, ending, queue)?;
        return Ok(true);
    }
    let reviver = revivers.first().copied();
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
        // A foe's own Revival Blessing after the pass marks its user too, and one request
        // asks both sides (`both_revivals.rs`). Not ported: the partner's, as through
        // Copycat, its only way, since Pawmot alone learns Revival Blessing. Showdown
        // then asks the one player for both slots, and doesn't stop it naming the same
        // fainted Pokémon for both: `chooseSwitch` keeps no record of the revivals
        // chosen, and each `revivalblessing` action adds one to the Pokémon the side has
        // left, so reviving one twice counts it twice, and writes its `-heal` twice. A
        // legal M-D battle reaches it: Jolteon learns Copycat, and Revival Blessing has
        // no `failcopycat` flag. Reviving one twice leaves the side's `pokemonLeft` one
        // above the Pokémon it has with HP for the rest of the battle, and `faintMessages`
        // takes only one off for each faint, so it never gets back to 0, and `checkWin`
        // never ends the battle against that side. A port needs that count kept in the
        // saved state, since the engine counts the Pokémon left from their HP
        // (`Battle::left` in `faint.rs`), the win checks to read it, and a request asking
        // one player for both slots, whose revivals `commitChoices` sorts by their users'
        // Speed. `tests/both_revivals.rs` reaches this through Copycat.
        if others.iter().any(|&(position, _, by)| {
            by == Some(revival_blessing()) && Some(position.side) == reviver.map(|at| at.side)
        }) {
            return Err(StepError::Unported(Cow::Borrowed(
                "a Pokémon asked whom to revive with Revival Blessing together with its partner",
            )));
        }
    }
    let mut slots = fainted.unwrap_or_default();
    for &(position, pokemon, _) in &leaving {
        slots[pokemon.side.index()][slot_index(position.slot)] = true;
    }
    let (after, cause) = match ending {
        // Asked again for a revival passed on, alone, as after Revival Blessing's own
        // action.
        _ if others.is_empty() => (
            reviver.expect("someone is leaving"),
            SwitchCause::Move(revival_blessing()),
        ),
        // The move that switched out the Pokémon whose action it was, if it's leaving by
        // its own move, names the moment and is named on the line of the one replacing it.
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
    // Any other Pokémon leaving by a move it used, as one that bounced Parting Shot
    // back, has the move named too, as Showdown names it for every `switchFlag` that's
    // a move (`resolveAction`).
    let others_by_move = others
        .iter()
        .filter(|&&(position, _, _)| position != after)
        .filter_map(|&(position, _, by)| by.map(|by| (position, by)))
        .collect();
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        turn_ended: queue.is_none(),
        queue: queue.unwrap_or_default(),
        after,
        cause,
        entering: Vec::new(),
        reviving: reviver.filter(|_| !others.is_empty()),
        reviving_too: None,
        switching: Vec::new(),
        revived: None,
        others_by_move,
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
    let passed = std::mem::take(&mut battle.revival_passed);
    for user in passed {
        if still_marked(battle, user)? {
            battle.mark_switching_out(user, Some(revival_blessing()));
            battle.revival_passed.push(user);
        }
    }
    Ok(())
}

/// Whether a Pokémon whose player passed on Revival Blessing is on the field with HP,
/// and its slot keeps the mark the move put there.
///
/// # Errors
///
/// If the user has moved off its marked slot, where Showdown throws.
fn still_marked(battle: &Battle<'_>, user: PokemonId) -> Result<bool, StepError> {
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
        return Ok(true);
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
    Ok(false)
}

/// Asks again, alone, both players who passed on Revival Blessing in one request
/// (`both_revivals.rs`), at `reviving` and `reviving_too`, as Showdown's `runAction`
/// finds both users still marked after `ending`'s action.
///
/// # Errors
///
/// If others leave after the same action too, which isn't supported.
fn both_passed(
    battle: &mut Battle<'_>,
    reviving: Position,
    reviving_too: Position,
    others: &[(Position, PokemonId, Option<MoveId>)],
    ending: Ending,
    queue: Option<TurnQueue>,
) -> Result<(), StepError> {
    if !others.is_empty() {
        return Err(StepError::Unported(Cow::Borrowed(
            "both players who passed on Revival Blessing asked again together with switches",
        )));
    }
    let after = match ending {
        Ending::Move(after) | Ending::SwitchIn(after) => after,
        // Can't happen: the end of the turn takes the marks off before anyone is asked
        // after it (`turn.rs`).
        Ending::Turn => {
            return Err(StepError::Unported(Cow::Borrowed(
                "both players who passed on Revival Blessing asked again after the end of the turn",
            )));
        }
    };
    let mut slots = [[false; 2]; 2];
    for at in [reviving, reviving_too] {
        slots[at.side.index()][slot_index(at.slot)] = true;
    }
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        turn_ended: queue.is_none(),
        queue: queue.unwrap_or_default(),
        after,
        cause: SwitchCause::Action,
        entering: Vec::new(),
        reviving: Some(reviving),
        reviving_too: Some(reviving_too),
        switching: Vec::new(),
        revived: None,
        others_by_move: Vec::new(),
    });
    Ok(())
}

/// The index of a slot in a request's slots.
const fn slot_index(slot: Slot) -> usize {
    match slot {
        Slot::A => 0,
        Slot::B => 1,
    }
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
