//! Moves that switch their user out partway through the turn, such as U-turn, Volt
//! Switch and Flip Turn: Showdown's `switchFlag` and its mid-turn switch request.
//!
//! An attack with `selfSwitch` that hits marks its user to switch out, if the user
//! still has HP and its side has someone to bring in (before patch 2026.9.9, whether or
//! not anyone can come in). A user that faints before its action is over doesn't
//! switch, as Showdown's `faint` clears the mark.
//!
//! Once the move's action is over, after the check for waiting effects that ends every
//! action, Showdown asks the user's player who comes in, and the other player waits
//! (`switch_request.rs`, which gives Pursuit its chance first). The turn stops there,
//! with the moves still to come kept in the state, in the order Showdown's queue has
//! them, with their fractions of priority (`RestOfTurn`). The step that takes the
//! choice brings the Pokémon in as a replacement (`replacements.rs`), its switch line
//! naming the move (`[from] U-turn`), with its rolls named after the move's user
//! (`t1:after-p1a:switch-order`), and then plays the rest of the turn (`turn.rs`).
//!
//! Revival Blessing uses the same request to ask which fainted Pokémon to revive
//! (`moves/revivalblessing.rs`): its user is marked whether or not anyone can come in,
//! and Pursuit gets no chance, since the user stays.
//!
//! Parting Shot marks its user from its code, only if it lowered a stat
//! (`moves/partingshot.rs`), and Chilly Reception after setting the snow
//! (`moves/chillyreception.rs`). A Pokémon that bounces Parting Shot back with Magic
//! Bounce is its user (`bounced_move.rs`), so it's marked by the move during its foe's
//! action, and the line for the one replacing it names the move too.
//!
//! Baton Pass and Shed Tail mark their users too (`moves/batonpass.rs`,
//! `moves/shedtail.rs`). Their `self` effect sets Showdown's `skipPursuit`, so Pursuit
//! gets no chance and there's no check for waiting effects before the request. The
//! Pokémon chosen gets what they pass on as it comes in (`send_out.rs`).
//!
//! An Eject Button marks its holder too, with no move (Showdown's `switchFlag = true`,
//! `effects/items/ejectbutton.rs`), and so does Emergency Exit after a move's damage
//! (`emergency_exit.rs`). Champions' Eject Button, unlike the main games', leaves a
//! U-turn user's mark, so both can be marked after one action, and one request asks
//! for both. Each switch line names the move that marked the Pokémon leaving, if a move
//! did, whether or not it was that Pokémon's action, as Showdown names it for every
//! `switchFlag` that's a move.

use std::borrow::Cow;

use ps_data::SelfSwitch;

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::state::TurnQueue;
use crate::switch_request::{self, Ending};
use crate::turn;
use crate::use_move::MoveAction;
use crate::{MoveId, PatchId, PokemonId, Position, StepError};

/// The first patch whose Showdown marks a Pokémon to switch out by its own move only if
/// its side has someone to bring in (`runMoveEffects`).
const MARKED_ONLY_IF_REPLACED_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

impl Battle<'_> {
    /// Marks a Pokémon to switch out once its move's action is over, if it still has HP
    /// and its side has someone to bring in, unless it's a Dondozo with a Tatsugiri
    /// inside its mouth through Commander (`conditions/commanding.rs`). Before patch
    /// 2026.9.9, Showdown marks it with no one to bring in too, and drops the mark only
    /// once the action is over (`switch_request.rs`), so for the rest of the action it
    /// counts as leaving, as to Symbiosis.
    pub(crate) fn switch_out(&mut self, user: PokemonId, id: MoveId) {
        if self.state.pokemon(user).hp() > 0
            && (self.can_bring_in(user.side) || self.state.patch() < MARKED_ONLY_IF_REPLACED_FROM)
            && commanding::commander_of(self, user).is_none()
        {
            self.mark_switching_out(user, Some(id));
        }
    }

    /// Marks a Pokémon that used Revival Blessing to be asked who it revives once its
    /// action is over. Showdown marks it as switching out, whoever can come in.
    pub(crate) fn revive_later(&mut self, user: PokemonId) {
        if self.state.pokemon(user).hp() > 0 {
            self.mark_switching_out(user, Some(revival_blessing()));
        }
    }

    /// Marks a Pokémon to switch out once the action is over, by `by`, the move it used
    /// that switches it out, or by nothing, as an Eject Button marks its holder
    /// (Showdown's `switchFlag = true`). A mark it had already is replaced.
    pub(crate) fn mark_switching_out(&mut self, pokemon: PokemonId, by: Option<MoveId>) {
        self.unmark_switching_out(pokemon);
        self.switching_out.push((pokemon, by));
    }

    /// Takes away a Pokémon's mark to switch out, if it has one.
    pub(crate) fn unmark_switching_out(&mut self, pokemon: PokemonId) {
        self.switching_out.retain(|(id, _)| *id != pokemon);
    }

    /// Whether a Pokémon is marked to switch out once the action is over: Showdown's
    /// `switchFlag`, set to anything.
    pub(crate) fn marked_to_switch(&self, pokemon: PokemonId) -> bool {
        self.switching_out.iter().any(|(id, _)| *id == pokemon)
    }

    /// Whether a Pokémon is marked to switch out by something other than its own move, as
    /// by Emergency Exit: Showdown's `switchFlag === true`.
    pub(crate) fn marked_without_move(&self, pokemon: PokemonId) -> bool {
        self.switching_out
            .iter()
            .any(|&(id, by)| id == pokemon && by.is_none())
    }

    /// Whether anyone is marked to switch out by something other than their own move,
    /// as by an Eject Button: Showdown's `switchFlag === true`.
    pub(crate) fn anyone_marked_without_move(&self) -> bool {
        self.switching_out.iter().any(|(_, by)| by.is_none())
    }
}

/// What a move that switches its user out passes on to the Pokémon that comes in, if
/// anything: Baton Pass's stat stages and conditions, or Shed Tail's substitute.
pub(crate) fn passes(battle: &Battle<'_>, source: MoveId) -> Option<SelfSwitch> {
    match battle.patch.moves[source.as_str()].self_switch {
        Some(passed @ (SelfSwitch::CopyVolatile | SelfSwitch::ShedTail)) => Some(passed),
        _ => None,
    }
}

/// Revival Blessing, which uses the switch request to pick whom to revive.
pub(crate) fn revival_blessing() -> MoveId {
    MoveId::new("revivalblessing").expect("Revival Blessing is a move")
}

/// After the action of the Pokémon at `after`, stops the turn to ask who replaces each
/// Pokémon marked to switch out, keeping `actions`, the moves still to come
/// (`switch_request.rs`). Says whether it stopped.
pub(crate) fn stop(
    battle: &mut Battle<'_>,
    after: Position,
    actions: &[(MoveAction, i8)],
) -> Result<bool, StepError> {
    let white_herb_checks = battle.queued_herb_checks();
    // Revival Blessing's request goes on with the moves alone (`revival.rs`). No
    // Champions battle can reach this: White Herb queues checks only before 2026.6.17,
    // and no Pokémon in regulation M-A, the one played then, has Revival Blessing, nor
    // can Copycat, the one move of M-A's that calls another's, copy it there.
    if !white_herb_checks.is_empty()
        && (!battle.revival_passed.is_empty()
            || battle
                .switching_out
                .iter()
                .any(|&(_, by)| by == Some(revival_blessing())))
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "White Herb's queued check waiting through Revival Blessing's request, before 2026.6.17",
        )));
    }
    let queue = TurnQueue {
        moves: actions.to_vec(),
        white_herb_checks,
        ..TurnQueue::default()
    };
    let asked = switch_request::ask(battle, None, Ending::Move(after), Some(queue))?;
    // The checks wait in the state, with the moves (`replacements.rs`). With no request,
    // the queue made here is thrown away, so they stay in `battle.herb_checks` and run
    // after this move as usual (`turn.rs`).
    if asked {
        // A move moved up to go next would go before the checks and the effects of the
        // Pokémon coming in, as Showdown's queue is sorted after the switch, and the
        // engine runs both right after the switch lines (`replacements.rs`).
        if !battle.herb_checks.is_empty() && turn::moved_up_to_come(actions) {
            return Err(StepError::Unported(Cow::Borrowed(
                "White Herb's queued check waiting through a switch request behind a move moved up, before 2026.6.17",
            )));
        }
        battle.herb_checks.clear();
    }
    Ok(asked)
}
