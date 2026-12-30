//! Making a recorded change again: [`BattleState::apply`], which the parity checker's
//! trace-consistency test uses to check that a step's changes, made on the state before
//! it, give the state after it, but for the four things the trace leaves out
//! (`trace/change.rs`).
//!
//! A change that names what happened, such as a Pokémon leaving the field, is made again
//! from the state as it is, with the same code the step used, so it comes out the same
//! only if every earlier write was recorded too.

use super::pokemon::set_order;
use super::side::swap;
use crate::conditions::{ConditionValue, replay};
use crate::trace::ConditionChange;
use crate::{BattleState, Change, Holder, PokemonId};

impl BattleState {
    /// Makes a change from a step's trace again, on the state as it was just before it.
    /// Made in order, on the state before the step, a step's changes give the state after
    /// it, but for the counts that name its rolls, the turn, how far the battle has got
    /// and the rest of a turn waiting for a switch, which the trace leaves out.
    ///
    /// **Unstable until the engine's first release**, as the trace is. It's for checking
    /// the trace, and for showing the battle partway through a step.
    ///
    /// # Panics
    ///
    /// If the change can't have come from this state, such as one to a move the Pokémon
    /// doesn't have.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of change, which is clearest in one place"
    )]
    pub fn apply(&mut self, change: &Change) {
        match change {
            Change::Boost {
                pokemon, stat, to, ..
            } => self.pokemon_mut(pokemon.id).boosts_mut().set(*stat, *to),
            Change::Hp { pokemon, to, .. } => self.pokemon_mut(pokemon.id).set_hp(*to),
            Change::Pp {
                pokemon, id, to, ..
            } => self.move_slot(pokemon.id, *id).pp = *to,
            Change::MoveUsed { pokemon, id, used } => self.move_slot(pokemon.id, *id).used = *used,
            Change::Disabled {
                pokemon,
                id,
                disabled,
                hidden,
            } => {
                let slot = self.move_slot(pokemon.id, *id);
                slot.disabled = *disabled;
                slot.hidden = *hidden;
            }
            Change::Status { pokemon, state, .. } => {
                *self.pokemon_mut(pokemon.id).status_mut() = Some(*state);
            }
            Change::StatusCured { pokemon, .. } => {
                *self.pokemon_mut(pokemon.id).status_mut() = None;
            }
            Change::Condition {
                on, what, state, ..
            } => match (state, on) {
                (ConditionValue::Status(status), Holder::Pokemon(pokemon)) => {
                    let ended = *what == ConditionChange::Ended;
                    *self.pokemon_mut(pokemon.id).status_mut() = (!ended).then_some(*status);
                }
                _ => replay::apply(self, *on, *what, state),
            },
            Change::MarkedFainted { pokemon, marked } => {
                self.pokemon_mut(pokemon.id).set_marked_fainted(*marked);
            }
            Change::Switched { came_in, .. } => {
                let slot = came_in
                    .position
                    .expect("one that came in is on the field")
                    .slot;
                swap(&mut self.side_mut(came_in.id.side).lineup, came_in.id, slot);
            }
            Change::LeftField { pokemon } => {
                replay::left_field(self, pokemon.id);
                // One waiting in its slot off the field leaves it to switch back in.
                if self.off_field_in_slot == Some(pokemon.id) {
                    self.off_field_in_slot = None;
                }
            }
            Change::OffFieldInSlot { pokemon } => self.off_field_in_slot = Some(pokemon.id),
            Change::Lineup { side, lineup } => self.side_mut(*side).lineup.clone_from(lineup),
            Change::Forme { .. } => self.apply_forme(change),
            Change::Transformed { pokemon, moves } => {
                self.pokemon_mut(pokemon.id).transform_moves(moves.clone());
            }
            Change::CanMega { pokemon, to } => self.pokemon_mut(pokemon.id).set_can_mega(*to),
            Change::Ability { pokemon, to, .. } => self.pokemon_mut(pokemon.id).set_ability(*to),
            Change::CurrentAbilityState { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_ability_state(*to);
            }
            Change::ItemState { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_item_state(*to);
            }
            Change::ItemUsedUp { pokemon, .. } | Change::ItemLost { pokemon, .. } => {
                self.pokemon_mut(pokemon.id).lose_item();
            }
            Change::ItemSet { pokemon, to, .. } => self.pokemon_mut(pokemon.id).set_item(*to),
            Change::ItemHistory { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_item_history(*to);
            }
            Change::SyrupTriggered { pokemon } => {
                self.pokemon_mut(pokemon.id).set_syrup_triggered();
            }
            Change::BondTriggered { pokemon } => {
                self.pokemon_mut(pokemon.id).set_bond_triggered();
            }
            Change::HeroMessageDisplayed { pokemon } => {
                self.pokemon_mut(pokemon.id).set_hero_message_displayed();
            }
            Change::StartOrder {
                pokemon, of, to, ..
            } => set_order(self.pokemon_mut(pokemon.id), *of, *to),
            Change::Numbered { order } => {
                let next = self.take_start_order(true);
                assert_eq!(next, *order, "numbers are handed out in order");
            }
            Change::RecordedSpeed { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_recorded_speed(*to);
            }
            Change::StoredStats { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_stored_stats(*to);
            }
            Change::LastMove { pokemon, to, .. } => self.pokemon_mut(pokemon.id).set_last_move(*to),
            Change::LastMoveUsed { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_last_move_used(*to);
            }
            Change::Types { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_type_change(to.clone());
            }
            Change::LastMoveTarget { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_last_move_target(*to);
            }
            Change::BattleLastMove { to, .. } => self.last_move = *to,
            Change::TurnHistory { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_turn_history(*to);
            }
            Change::TimesAttacked { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_times_attacked(*to);
            }
            Change::ActiveTurns { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_active_turns(*to);
            }
            Change::ActiveMoveActions { pokemon, to, .. } => {
                self.pokemon_mut(pokemon.id).set_active_move_actions(*to);
            }
            Change::AttackedBy { pokemon, attackers } => {
                self.pokemon_mut(pokemon.id)
                    .set_attacked_by(attackers.clone());
            }
            Change::Trapped { pokemon, to, .. } => self.pokemon_mut(pokemon.id).set_trapped(*to),
            Change::Unseen { pokemon, to, .. } => self.pokemon_mut(pokemon.id).set_unseen(*to),
            Change::Revealed { side, revealed } => {
                self.side_mut(*side).revealed.clone_from(revealed);
            }
            Change::Fainted { pokemon } => self.side_mut(pokemon.id.side).count_fainted(),
            // It writes nothing of its own.
            Change::Dragged { .. } => {}
        }
    }

    /// Makes a [`Change::Forme`] again.
    fn apply_forme(&mut self, change: &Change) {
        if let Change::Forme {
            pokemon,
            species,
            types,
            stats,
            base_ability,
            lasts,
        } = change
        {
            self.pokemon_mut(pokemon.id)
                .set_forme(*species, types, *stats, *base_ability, *lasts);
        }
    }

    /// One of a Pokémon's moves, for the writes in `moves.rs` and for [`Self::apply`].
    pub(super) fn move_slot(
        &mut self,
        pokemon: PokemonId,
        id: crate::MoveId,
    ) -> &mut crate::MoveSlot {
        self.pokemon_mut(pokemon)
            .moves_mut()
            .iter_mut()
            .find(|slot| slot.id == id)
            .expect("only a move the Pokémon has")
    }
}
