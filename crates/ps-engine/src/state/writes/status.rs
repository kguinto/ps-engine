//! The writes that start, change and cure a Pokémon's status: with
//! `conditions/lifecycle.rs` for other conditions, the only code that changes
//! conditions.
//!
//! Each writes no line: the caller does (`set_status.rs`), or the status's own handlers.
//! A status that starts is numbered as Showdown's `setStatus` numbers it
//! (`numbering.rs`).

use crate::battle::Battle;
use crate::conditions::{ConditionKind, ConditionValue, StartOrder, Status, Toxic};
use crate::trace::{Bearer, ConditionChange};
use crate::{Change, OrderOf, PokemonId};

impl Battle<'_> {
    /// Gives a Pokémon a status, in place of any it has, numbered if it's on the field.
    /// The caller has checked that it can have it, and runs its start handler.
    pub(crate) fn start_status(&mut self, pokemon: PokemonId, status: Status) {
        self.number_status(pokemon);
        *self.state.pokemon_mut(pokemon).status_mut() = Some(status);
        self.trace_change(|battle| Change::Status {
            pokemon: battle.pokemon_ref(pokemon),
            status: status.status_id(),
            state: status,
        });
    }

    /// Changes the state of a Pokémon's status, if it has one, as sleep counts down.
    pub(crate) fn update_status(&mut self, pokemon: PokemonId, change: impl FnOnce(&mut Status)) {
        let holder = self.state.pokemon_mut(pokemon);
        let order = holder.status_order();
        let Some(status) = holder.status_mut().as_mut() else {
            return;
        };
        let before = *status;
        change(status);
        let after = *status;
        if after == before {
            return;
        }
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(Bearer::Pokemon(pokemon)),
            effect: after.effect(),
            what: ConditionChange::Changed,
            left: None,
            order,
            state: ConditionValue::Status(after),
        });
    }

    /// Toxic poison counts from the start again as its holder comes in: Showdown's
    /// `onSwitchIn` for it, which says nothing, so its place among what acts then can't
    /// matter.
    pub(crate) fn restart_toxic(&mut self, pokemon: PokemonId) {
        self.update_status(pokemon, |status| {
            if let Status::Toxic(toxic) = status {
                *toxic = Toxic { stage: 0 };
            }
        });
    }

    /// Takes away a Pokémon's status, with no line: the caller writes any. Its status's
    /// state is made again with no id, so its number goes back to 0, as Showdown's
    /// `setStatus('')` does.
    pub(crate) fn clear_status(&mut self, pokemon: PokemonId) {
        let Some(status) = self.state.pokemon_mut(pokemon).status_mut().take() else {
            return;
        };
        self.write_order(pokemon, OrderOf::Status, StartOrder::NONE);
        self.trace_change(|battle| Change::StatusCured {
            pokemon: battle.pokemon_ref(pokemon),
            status: status.status_id(),
        });
    }
}
