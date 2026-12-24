//! The writes to a Pokémon's moves and what it did with them: PP, whether each move has
//! been used and is disabled, the move it used last, and whether its moves worked.

use crate::battle::Battle;
use crate::pokemon::MoveSlot;
use crate::{Change, MoveId, PokemonId};

impl Battle<'_> {
    fn move_slot(&mut self, pokemon: PokemonId, id: MoveId) -> &mut MoveSlot {
        self.state
            .pokemon_mut(pokemon)
            .moves_mut()
            .iter_mut()
            .find(|slot| slot.id == id)
            .expect("only a move the Pokémon has")
    }

    /// Sets the PP of one of a Pokémon's moves.
    pub(crate) fn write_pp(&mut self, pokemon: PokemonId, id: MoveId, to: u8) {
        let slot = self.move_slot(pokemon, id);
        let from = slot.pp;
        slot.pp = to;
        if from != to {
            self.trace_change(|battle| Change::Pp {
                pokemon: battle.pokemon_ref(pokemon),
                id,
                from,
                to,
            });
        }
    }

    /// Sets whether one of a Pokémon's moves has been used since it came in.
    pub(crate) fn write_move_used(&mut self, pokemon: PokemonId, id: MoveId, used: bool) {
        let slot = self.move_slot(pokemon, id);
        if slot.used != used {
            slot.used = used;
            self.trace_change(|battle| Change::MoveUsed {
                pokemon: battle.pokemon_ref(pokemon),
                id,
                used,
            });
        }
    }

    /// Sets whether one of a Pokémon's moves is disabled, and whether its player isn't
    /// told.
    pub(crate) fn write_disabled(
        &mut self,
        pokemon: PokemonId,
        id: MoveId,
        disabled: bool,
        hidden: bool,
    ) {
        let slot = self.move_slot(pokemon, id);
        if (slot.disabled, slot.hidden) != (disabled, hidden) {
            slot.disabled = disabled;
            slot.hidden = hidden;
            self.trace_change(|battle| Change::Disabled {
                pokemon: battle.pokemon_ref(pokemon),
                id,
                disabled,
                hidden,
            });
        }
    }

    /// Sets the last move a Pokémon used.
    pub(crate) fn write_last_move(&mut self, pokemon: PokemonId, to: Option<MoveId>) {
        let from = self.state.pokemon(pokemon).last_move();
        if from != to {
            self.state.pokemon_mut(pokemon).set_last_move(to);
            self.trace_change(|battle| Change::LastMove {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Sets whether a Pokémon's moves worked, this turn and last: Showdown's
    /// `moveThisTurnResult` and `moveLastTurnResult`, as far as whether they're truthy.
    pub(crate) fn write_move_worked(
        &mut self,
        pokemon: PokemonId,
        this_turn: bool,
        last_turn: bool,
    ) {
        if self.state.pokemon(pokemon).move_worked() != (this_turn, last_turn) {
            self.state
                .pokemon_mut(pokemon)
                .set_move_worked(this_turn, last_turn);
            self.trace_change(|battle| Change::MoveWorked {
                pokemon: battle.pokemon_ref(pokemon),
                this_turn,
                last_turn,
            });
        }
    }

    /// Says whether a Pokémon's move this turn worked, as Showdown's `moveThisTurnResult`.
    pub(crate) fn write_move_worked_this_turn(&mut self, pokemon: PokemonId, worked: bool) {
        let (_, last_turn) = self.state.pokemon(pokemon).move_worked();
        self.write_move_worked(pokemon, worked, last_turn);
    }

    /// Counts another turn on the field for a Pokémon, and keeps whether its move this
    /// turn worked as last turn's, as Showdown's `endTurn` does.
    pub(crate) fn write_end_of_turn(&mut self, pokemon: PokemonId) {
        let holder = self.state.pokemon(pokemon);
        let turns = holder.active_turns().saturating_add(1);
        let (this_turn, _) = holder.move_worked();
        self.write_active_turns(pokemon, turns);
        self.write_move_worked(pokemon, false, this_turn);
    }

    /// Starts counting a Pokémon's turns on the field again, and forgets which moves it
    /// used there, as it comes in.
    pub(crate) fn write_came_in(&mut self, pokemon: PokemonId) {
        self.write_active_turns(pokemon, 0);
        let ids: Vec<MoveId> = self
            .state
            .pokemon(pokemon)
            .moves()
            .iter()
            .map(|slot| slot.id)
            .collect();
        for id in ids {
            self.write_move_used(pokemon, id, false);
        }
    }
}
