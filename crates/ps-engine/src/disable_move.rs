//! The `DisableMove` event: which of a Pokémon's moves its effects, its foes' and the
//! field's disable as the turn starts, as Showdown's `runEvent('DisableMove')` in
//! `endTurn`.
//!
//! The event runner (`event_runner.rs`) collects the handlers as Showdown's
//! `findEventHandlers` does: the Pokémon's own `onDisableMove` (its status, conditions,
//! ability, item and slot's conditions), each foe's `onFoeDisableMove`, its side's
//! conditions' and the field's `onDisableMove`. No effect in Champions has an
//! `onAllyDisableMove` or `onAnyDisableMove`, so they aren't asked. None has a priority,
//! so the handlers go by their holders' recorded speed and then by kind of effect, and
//! two conditions on one Pokémon, such as Taunt and Torment, always tie. Showdown
//! shuffles them, which uses a random number, so the tie is settled by the roll named
//! after the Pokémon's position, counted each time it comes up in the turn, tie or not:
//! `t3:disable-move-p1a:effect-order`. The order changes nothing else, as a move
//! disabled in sight stays so whoever disables it. A fainted Pokémon isn't on the field
//! to Showdown, so only the field's handlers answer for it.
//!
//! Each handler marks moves in [`DisabledMoves`], in sight or, as Imprison does, out of
//! sight. The start of the turn (`options/restrictions.rs`) adds what the moves do
//! themselves, such as a move that can't be used twice in a row, and writes the result
//! to the slots.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{Handler, Moment, MoveId, PokemonId, Question, StepError};

/// The moves an event's handlers disabled, and whether its Pokémon may have a move
/// disabled out of sight (Showdown's `maybeDisabled`).
#[derive(Debug, Default)]
pub(crate) struct DisabledMoves {
    shown: Vec<MoveId>,
    hidden: Vec<MoveId>,
    /// Whether a move might be disabled without its player being told which, as
    /// Imprison makes it.
    pub maybe_disabled: bool,
}

impl DisabledMoves {
    /// Disables a move in sight, as Showdown's `disableMove(id)`.
    pub(crate) fn disable(&mut self, id: MoveId) {
        if !self.shown.contains(&id) {
            self.shown.push(id);
        }
    }

    /// Disables a move out of sight, as Showdown's `disableMove(id, true)`. A move
    /// disabled in sight too, before or after, stays in sight.
    pub(crate) fn disable_hidden(&mut self, id: MoveId) {
        if !self.hidden.contains(&id) {
            self.hidden.push(id);
        }
    }

    /// Whether a move is disabled in sight.
    pub(crate) fn shown(&self, id: MoveId) -> bool {
        self.shown.contains(&id)
    }

    /// Whether a move is disabled out of sight only.
    pub(crate) fn hidden(&self, id: MoveId) -> bool {
        !self.shown(id) && self.hidden.contains(&id)
    }
}

/// Disables in sight each of a Pokémon's moves that `blocks` picks, as most handlers
/// do, looping over Showdown's `moveSlots`.
pub(crate) fn disable_each(
    battle: &Battle<'_>,
    pokemon: PokemonId,
    disabled: &mut DisabledMoves,
    blocks: impl Fn(MoveId) -> bool,
) {
    for slot in battle.state.pokemon(pokemon).moves() {
        if blocks(slot.id) {
            disabled.disable(slot.id);
        }
    }
}

/// Runs the `DisableMove` event for a Pokémon on the field, giving what its handlers
/// disabled.
///
/// # Errors
///
/// If a handler returns one, or the tie's roll can't be made.
pub(crate) fn run(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<DisabledMoves, StepError> {
    let hook = |hooks: &Hooks| hooks.disable_move.map(|run| (0, run));
    let mut found = Vec::new();
    let holders = battle.event_holders(pokemon, None);
    if holders.own {
        found = event_runner::on_pokemon(battle, pokemon, Handler::DisableMove, hook);
        for &foe in &holders.foes {
            found.extend(event_runner::on_pokemon(
                battle,
                foe,
                Handler::FoeDisableMove,
                |hooks| hooks.foe_disable_move.map(|run| (0, run)),
            ));
        }
        found.extend(event_runner::on_side(
            &battle.state,
            pokemon.side,
            Handler::DisableMove,
            hook,
        ));
    }
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::DisableMove,
        hook,
    ));
    let position = battle
        .state
        .position(pokemon)
        .expect("only a Pokémon on the field has its moves checked");
    let name = battle.count_at(Moment::DisableMove(position), Question::EffectOrder);
    let mut disabled = DisabledMoves::default();
    battle.run_event(name, found, |battle, handler| {
        (handler.hook)(battle, handler.holder, pokemon, &mut disabled)?;
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(disabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> MoveId {
        MoveId::new(name).expect("a move")
    }

    #[test]
    fn a_move_disabled_in_sight_stays_so_in_either_order() {
        let mut shown_first = DisabledMoves::default();
        shown_first.disable(id("bodyslam"));
        shown_first.disable_hidden(id("bodyslam"));
        let mut hidden_first = DisabledMoves::default();
        hidden_first.disable_hidden(id("bodyslam"));
        hidden_first.disable(id("bodyslam"));
        for disabled in [shown_first, hidden_first] {
            assert!(disabled.shown(id("bodyslam")));
            assert!(!disabled.hidden(id("bodyslam")));
        }
    }

    #[test]
    fn a_move_disabled_only_out_of_sight_is_hidden() {
        let mut disabled = DisabledMoves::default();
        disabled.disable_hidden(id("bodyslam"));
        assert!(!disabled.shown(id("bodyslam")));
        assert!(disabled.hidden(id("bodyslam")));
        assert!(!disabled.hidden(id("nastyplot")));
    }
}
