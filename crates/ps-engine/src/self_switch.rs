//! Moves that switch their user out partway through the turn, such as U-turn, Volt
//! Switch and Flip Turn: Showdown's `switchFlag` and its mid-turn switch request.
//!
//! An attack with `selfSwitch` that hits marks its user to switch out, if the user
//! still has HP and its side has someone to bring in. A user that faints before its
//! action is over doesn't switch, as Showdown's `faint` clears the mark.
//!
//! Once the move's action is over, after the check for waiting effects that ends every
//! action, Showdown gives Pursuit its chance, which checks for waiting effects again,
//! though Champions has no Pursuit. Then it asks the user's player who
//! comes in, and the other player waits. The turn stops there: the step ends with the
//! moves still to come kept in the state, in the order Showdown's queue has them, with
//! their fractions of priority (`RestOfTurn`). The step that takes the choice brings the
//! Pokémon in as a replacement (`replacements.rs`), its switch line naming the move
//! (`[from] U-turn`), with its rolls named after the move's user
//! (`t1:after-p1a:switch-order`), and then plays the rest of the turn (`turn.rs`).
//!
//! Revival Blessing uses the same request to ask which fainted Pokémon to revive
//! (`moves/revivalblessing.rs`): its user is marked whether or not anyone can come in,
//! and Pursuit gets no chance, since the user stays.
//!
//! Parting Shot marks its user from its code, only if it lowered a stat
//! (`moves/partingshot.rs`), and Chilly Reception after setting the snow
//! (`moves/chillyreception.rs`).
//!
//! Baton Pass and Shed Tail mark their users too (`moves/batonpass.rs`,
//! `moves/shedtail.rs`). Their `self` effect sets Showdown's `skipPursuit`, so Pursuit
//! gets no chance and there's no check for waiting effects before the request. The
//! Pokémon chosen gets what they pass on as it comes in (`send_out.rs`).
//!
//! An Eject Button marks its holder too, with no move (Showdown's `switchFlag = true`,
//! `effects/items/ejectbutton.rs`). Champions' Eject Button, unlike the main games',
//! leaves a U-turn user's mark, so both can be marked after one action: each gets
//! Pursuit's chance in turn, by sides then slots, and one request asks both players at
//! once (`replacements.rs`). Only the Pokémon whose action it was has its move named on
//! the switch line. Marks of Pokémon no longer on the field, as one a Red Card dragged
//! out (`drag.rs`), or out of HP, are dropped.

use ps_data::SelfSwitch;

use crate::battle::Battle;
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::use_move::MoveAction;
use crate::{MoveId, PokemonId, Position, Slot, StepError};

impl Battle<'_> {
    /// Marks a Pokémon to switch out once its move's action is over, if it still has HP
    /// and its side has someone to bring in.
    pub(crate) fn switch_out(&mut self, user: PokemonId, id: MoveId) {
        if self.state.pokemon(user).hp() > 0 && self.can_bring_in(user.side) {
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
/// Pokémon marked to switch out, keeping `actions`, the moves still to come. Says
/// whether it stopped.
pub(crate) fn stop(
    battle: &mut Battle<'_>,
    after: Position,
    actions: &[(MoveAction, i8)],
) -> Result<bool, StepError> {
    let leaving = marked_leaving(battle);
    if leaving.is_empty() {
        battle.switching_out.clear();
        return Ok(false);
    }
    for &(_, _, by) in &leaving {
        // Pursuit's chance, then the check for waiting effects after it. Showdown skips
        // it for Revival Blessing, whose user doesn't leave, and for Baton Pass and
        // Shed Tail.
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
    let mut slots = [[false; 2]; 2];
    for &(position, pokemon, _) in &leaving {
        let slot = match position.slot {
            Slot::A => 0,
            Slot::B => 1,
        };
        slots[pokemon.side.index()][slot] = true;
    }
    // The line for one coming in names the move that switched out the Pokémon whose
    // action it was, if it's leaving by its own move.
    let cause = leaving
        .iter()
        .find(|&&(position, _, _)| position == after)
        .and_then(|&(_, _, by)| by)
        .map_or(SwitchCause::Action, SwitchCause::Move);
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        queue: TurnQueue {
            moves: actions.to_vec(),
            ..TurnQueue::default()
        },
        turn_ended: false,
        after,
        cause,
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
