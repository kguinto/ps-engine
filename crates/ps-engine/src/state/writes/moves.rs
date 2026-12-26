//! The writes to a Pokémon's moves and what it did with them: PP, whether each move has
//! been used and is disabled, the move it used last and the one it last set out to use,
//! what happened to it this turn and last, and how many times attacks have hit it.

use crate::battle::Battle;
use crate::last_move::MoveUsed;
use crate::{Change, MoveId, MoveResult, PokemonId, Position, TurnHistory};

impl Battle<'_> {
    /// Sets the PP of one of a Pokémon's moves.
    pub(crate) fn write_pp(&mut self, pokemon: PokemonId, id: MoveId, to: u8) {
        let slot = self.state.move_slot(pokemon, id);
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
        let slot = self.state.move_slot(pokemon, id);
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
        let slot = self.state.move_slot(pokemon, id);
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

    /// Sets the last move a Pokémon set out to use (`last_move.rs`).
    pub(crate) fn write_last_move_used(&mut self, pokemon: PokemonId, to: Option<MoveUsed>) {
        let from = self.state.pokemon(pokemon).last_move_used();
        if from != to {
            self.state.pokemon_mut(pokemon).set_last_move_used(to);
            self.trace_change(|battle| Change::LastMoveUsed {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Sets where a Pokémon's last move was aimed.
    pub(crate) fn write_last_move_target(&mut self, pokemon: PokemonId, to: Option<Position>) {
        let from = self.state.pokemon(pokemon).last_move_target();
        if from != to {
            self.state.pokemon_mut(pokemon).set_last_move_target(to);
            self.trace_change(|battle| Change::LastMoveTarget {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Sets the move used last in the battle.
    pub(crate) fn write_battle_last_move(&mut self, to: Option<MoveId>) {
        let from = self.state.last_move;
        if from != to {
            self.state.last_move = to;
            self.trace_change(|_| Change::BattleLastMove { from, to });
        }
    }

    /// Changes what a Pokémon keeps of what happened to it this turn and last
    /// (`turn_history.rs`).
    pub(crate) fn update_turn_history(
        &mut self,
        pokemon: PokemonId,
        change: impl FnOnce(&mut TurnHistory),
    ) {
        let from = self.state.pokemon(pokemon).turn_history();
        let mut to = from;
        change(&mut to);
        if from != to {
            self.state.pokemon_mut(pokemon).set_turn_history(to);
            self.trace_change(|battle| Change::TurnHistory {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Says how a Pokémon's move this turn went, as Showdown's `moveThisTurnResult`.
    pub(crate) fn write_move_result(&mut self, pokemon: PokemonId, result: MoveResult) {
        self.update_turn_history(pokemon, |history| history.move_this_turn = result);
    }

    /// Sets how many times attacks have hit a Pokémon since it came in.
    pub(crate) fn write_times_attacked(&mut self, pokemon: PokemonId, to: u16) {
        let from = self.state.pokemon(pokemon).times_attacked();
        if from != to {
            self.state.pokemon_mut(pokemon).set_times_attacked(to);
            self.trace_change(|battle| Change::TimesAttacked {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Counts another turn on the field for a Pokémon, as Showdown's `endTurn` does.
    pub(crate) fn write_end_of_turn(&mut self, pokemon: PokemonId) {
        let turns = self.state.pokemon(pokemon).active_turns().saturating_add(1);
        self.write_active_turns(pokemon, turns);
    }

    /// Starts counting a Pokémon's turns and move actions on the field again, and
    /// forgets which moves it used there, as it comes in.
    pub(crate) fn write_came_in(&mut self, pokemon: PokemonId) {
        self.write_active_turns(pokemon, 0);
        self.write_active_move_actions(pokemon, 0);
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
