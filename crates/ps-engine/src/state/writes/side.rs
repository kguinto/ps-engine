//! The writes to a side, and to the battle's count of effects' states: the lineup, a
//! Pokémon coming in in another's place, a Pokémon fainting, what refused choices have
//! shown, and the next number for an effect's state.

use crate::battle::Battle;
use crate::conditions::StartOrder;
use crate::reveal::Revealed;
use crate::{Change, PokemonId, Position, SideId, Slot};

impl Battle<'_> {
    /// Sets a side's lineup, as it's chosen at team preview.
    pub(crate) fn write_lineup(&mut self, side: SideId, lineup: Vec<u8>) {
        if self.state.side(side).lineup == lineup {
            return;
        }
        let recorded = self.tracing().then(|| lineup.clone());
        self.state.side_mut(side).lineup = lineup;
        if let Some(lineup) = recorded {
            self.trace_change(|_| Change::Lineup { side, lineup });
        }
    }

    /// Counts a Pokémon fainting toward its side's total, which stops at 100, as
    /// Showdown's `faintMessages` does. Recorded whenever it happens, as
    /// [`Change::Fainted`].
    pub(crate) fn write_fainted(&mut self, pokemon: PokemonId) {
        let side = self.state.side_mut(pokemon.side);
        side.total_fainted = side.total_fainted.saturating_add(1).min(100);
        self.trace_change(|battle| Change::Fainted {
            pokemon: battle.pokemon_ref(pokemon),
        });
    }

    /// Puts a Pokémon in a position in its side's lineup, swapping places with whoever
    /// was there.
    pub(crate) fn write_switch(&mut self, came_in: PokemonId, position: Position) {
        let out = self.state.at(position).expect("someone is there");
        let out_ref = self.tracing().then(|| self.pokemon_ref(out));
        swap(
            &mut self.state.side_mut(came_in.side).lineup,
            came_in,
            position.slot,
        );
        if let Some(out) = out_ref {
            self.trace_change(|battle| Change::Switched {
                out,
                came_in: battle.pokemon_ref(came_in),
            });
        }
    }

    /// Sets what refused choices have shown a side's player.
    pub(crate) fn write_revealed(&mut self, side: SideId, revealed: Revealed) {
        if self.state.side(side).revealed == revealed {
            return;
        }
        let recorded = self.tracing().then(|| revealed.clone());
        self.state.side_mut(side).revealed = revealed;
        if let Some(revealed) = recorded {
            self.trace_change(|_| Change::Revealed { side, revealed });
        }
    }

    /// Hands out the next number for an effect's state, if Showdown numbers it
    /// (`BattleState::take_start_order`).
    pub(crate) fn take_start_order(&mut self, numbered: bool) -> StartOrder {
        let order = self.state.take_start_order(numbered);
        if numbered {
            self.trace_change(|_| Change::Numbered { order });
        }
        order
    }
}

/// Puts a Pokémon in a slot in its side's lineup, swapping places with whoever was there.
pub(super) fn swap(lineup: &mut [u8], pokemon: PokemonId, slot: Slot) {
    let from = lineup
        .iter()
        .position(|&index| index == pokemon.index)
        .expect("it was brought");
    lineup.swap(from, slot.index());
}
