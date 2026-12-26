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

use crate::battle::Battle;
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
    let mut slots = fainted.unwrap_or_default();
    for &(position, pokemon, _) in &leaving {
        let slot = match position.slot {
            Slot::A => 0,
            Slot::B => 1,
        };
        slots[pokemon.side.index()][slot] = true;
    }
    let (after, cause) = match ending {
        // The line for one coming in names the move that switched out the Pokémon whose
        // action it was, if it's leaving by its own move.
        Ending::Move(after) => {
            let by = leaving
                .iter()
                .find(|&&(position, _, _)| position == after)
                .and_then(|&(_, _, by)| by);
            (after, by.map_or(SwitchCause::Action, SwitchCause::Move))
        }
        Ending::SwitchIn(after) => (after, SwitchCause::ExitOnSwitchIn),
        Ending::Turn => (leaving[0].0, SwitchCause::ExitAtEnd),
    };
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        turn_ended: queue.is_none(),
        queue: queue.unwrap_or_default(),
        after,
        cause,
        entering: Vec::new(),
    });
    Ok(true)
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
