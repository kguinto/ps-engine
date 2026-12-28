//! The writes to a Pokémon other than its moves and status: HP, stat stages, ability,
//! item, what its item keeps of its own and what it keeps of its items, whether its
//! Supersweet Syrup has acted, the numbers of their states, forme, what effects have
//! changed of its types, its stats in battle, recorded Speed, its marks for fainting and
//! being trapped, attackers, and what it loses as it leaves the field.

use ps_data::Patch;

use crate::ability_state::AbilityState;
use crate::attacked_by::Attacker;
use crate::battle::Battle;
use crate::conditions::{StartOrder, Writer};
use crate::copied_boosts::ItemState;
use crate::pokemon::{FormeLasts, Trapping, Unseen};
use crate::pokemon_types::TypeChange;
use crate::{
    AbilityId, BoostStat, Change, ItemHistory, ItemId, OrderOf, PokemonId, SpeciesId, StatsTable,
};

impl Battle<'_> {
    /// Sets a Pokémon's HP. Says what it was.
    pub(crate) fn write_hp(&mut self, pokemon: PokemonId, to: u16) -> u16 {
        let from = self.state.pokemon(pokemon).hp();
        if from != to {
            self.state.pokemon_mut(pokemon).set_hp(to);
            self.trace_change(|battle| Change::Hp {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
        from
    }

    /// Sets one of a Pokémon's stat stages.
    pub(crate) fn write_boost(&mut self, pokemon: PokemonId, stat: BoostStat, to: i8) {
        let boosts = self.state.pokemon_mut(pokemon).boosts_mut();
        let from = boosts.get(stat);
        boosts.set(stat, to);
        if from != to {
            self.trace_change(|battle| Change::Boost {
                pokemon: battle.pokemon_ref(pokemon),
                stat,
                from,
                to,
            });
        }
    }

    /// Gives a Pokémon an ability, which makes its ability's state anew.
    pub(crate) fn write_ability(&mut self, pokemon: PokemonId, to: AbilityId) {
        let holder = self.state.pokemon(pokemon);
        let from = holder.ability();
        if from == to && holder.ability_state == AbilityState::NONE {
            return;
        }
        self.state.pokemon_mut(pokemon).set_ability(to);
        self.trace_change(|battle| Change::Ability {
            pokemon: battle.pokemon_ref(pokemon),
            from,
            to,
        });
    }

    /// Changes what a Pokémon's ability keeps of its own.
    pub(crate) fn update_ability_state(
        &mut self,
        pokemon: PokemonId,
        change: impl FnOnce(&mut AbilityState),
    ) {
        let from = self.state.pokemon(pokemon).ability_state;
        let mut to = from;
        change(&mut to);
        if from != to {
            self.state.pokemon_mut(pokemon).set_ability_state(to);
            self.trace_change(|battle| Change::AbilityState {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Changes what a Pokémon's item keeps of its own (`copied_boosts.rs`).
    pub(crate) fn update_item_state(
        &mut self,
        pokemon: PokemonId,
        change: impl FnOnce(&mut ItemState),
    ) {
        let from = self.state.pokemon(pokemon).item_state;
        let mut to = from;
        change(&mut to);
        if from != to {
            self.state.pokemon_mut(pokemon).set_item_state(to);
            self.trace_change(|battle| Change::ItemState {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Takes a Pokémon's item away because it was used up or eaten. The caller makes it
    /// the last item its holder used (`item_history.rs`).
    pub(crate) fn write_item_used_up(&mut self, pokemon: PokemonId, item: ItemId) {
        self.state.pokemon_mut(pokemon).lose_item();
        self.trace_change(|battle| Change::ItemUsedUp {
            pokemon: battle.pokemon_ref(pokemon),
            item,
        });
    }

    /// Changes what a Pokémon keeps of the items it has held (`item_history.rs`).
    pub(crate) fn update_item_history(
        &mut self,
        pokemon: PokemonId,
        change: impl FnOnce(&mut ItemHistory),
    ) {
        let from = self.state.pokemon(pokemon).item_history();
        let mut to = from;
        change(&mut to);
        if from != to {
            self.state.pokemon_mut(pokemon).set_item_history(to);
            self.trace_change(|battle| Change::ItemHistory {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Marks that a Pokémon's Supersweet Syrup has acted, for the rest of the battle.
    pub(crate) fn write_syrup_triggered(&mut self, pokemon: PokemonId) {
        self.state.pokemon_mut(pokemon).set_syrup_triggered();
        self.trace_change(|battle| Change::SyrupTriggered {
            pokemon: battle.pokemon_ref(pokemon),
        });
    }

    /// Marks that a Pokémon's Battle Bond has acted, for the rest of the battle.
    pub(crate) fn write_bond_triggered(&mut self, pokemon: PokemonId) {
        self.state.pokemon_mut(pokemon).set_bond_triggered();
        self.trace_change(|battle| Change::BondTriggered {
            pokemon: battle.pokemon_ref(pokemon),
        });
    }

    /// Marks that a Pokémon's Zero to Hero has said it changed forme, for the rest of the
    /// battle.
    pub(crate) fn write_hero_message_displayed(&mut self, pokemon: PokemonId) {
        self.state.pokemon_mut(pokemon).set_hero_message_displayed();
        self.trace_change(|battle| Change::HeroMessageDisplayed {
            pokemon: battle.pokemon_ref(pokemon),
        });
    }

    /// Sets a Pokémon's item, as Showdown's `setItem` does, or as a move that took it
    /// and failed puts it back.
    pub(crate) fn write_item(&mut self, pokemon: PokemonId, to: Option<ItemId>) {
        let from = self.state.pokemon(pokemon).item();
        if from == to {
            return;
        }
        self.state.pokemon_mut(pokemon).set_item(to);
        self.trace_change(|battle| Change::ItemSet {
            pokemon: battle.pokemon_ref(pokemon),
            from,
            to,
        });
    }

    /// Takes a Pokémon's item away without its being used, as when an Air Balloon pops
    /// or a move takes it.
    pub(crate) fn write_item_lost(&mut self, pokemon: PokemonId, item: ItemId) {
        self.state.pokemon_mut(pokemon).lose_item();
        self.trace_change(|battle| Change::ItemLost {
            pokemon: battle.pokemon_ref(pokemon),
            item,
        });
    }

    /// Sets the number of the state of a Pokémon's ability, item or status.
    pub(crate) fn write_order(&mut self, pokemon: PokemonId, of: OrderOf, to: StartOrder) {
        let holder = self.state.pokemon(pokemon);
        let from = match of {
            OrderOf::Ability => holder.ability_order(),
            OrderOf::Item => holder.item_order(),
            OrderOf::Status => holder.status_order(),
        };
        if from == to {
            return;
        }
        set_order(self.state.pokemon_mut(pokemon), of, to);
        self.trace_change(|battle| Change::StartOrder {
            pokemon: battle.pokemon_ref(pokemon),
            of,
            from,
            to,
        });
    }

    /// Sets a Pokémon's stats in battle, as Speed Swap and the splits do, keeping its
    /// maximum HP.
    pub(crate) fn write_stored_stats(&mut self, pokemon: PokemonId, to: StatsTable) {
        let from = *self.state.pokemon(pokemon).stats();
        self.state.pokemon_mut(pokemon).set_stored_stats(to);
        let to = *self.state.pokemon(pokemon).stats();
        if from != to {
            self.trace_change(|battle| Change::StoredStats {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Records a Pokémon's Speed, which orders effects.
    pub(crate) fn write_recorded_speed(&mut self, pokemon: PokemonId, to: i32) {
        let from = self.state.pokemon(pokemon).recorded_speed();
        if from != to {
            self.state.pokemon_mut(pokemon).set_recorded_speed(to);
            self.trace_change(|battle| Change::RecordedSpeed {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Changes a Pokémon into another forme, as Showdown's `setSpecies` does: its species,
    /// types and stats become the forme's, keeping its HP (`Pokemon::forme_stats`), and
    /// its recorded Speed becomes its new Speed stat. Its base ability becomes the one
    /// given, which is the forme's when the change gives it the forme's ability; the
    /// ability it has now is written apart (`forme_change.rs`).
    pub(crate) fn write_forme(
        &mut self,
        pokemon: PokemonId,
        species: SpeciesId,
        base_ability: AbilityId,
        lasts: FormeLasts,
        patch: &Patch,
    ) {
        let data = patch.pokedex[species.data_id()];
        let stats = self.state.pokemon(pokemon).forme_stats(species, patch);
        let shown = self.tracing().then(|| self.pokemon_ref(pokemon));
        self.state
            .pokemon_mut(pokemon)
            .set_forme(species, &data.types, stats, base_ability, lasts);
        if let Some(shown) = shown {
            self.trace_change(|_| Change::Forme {
                pokemon: shown,
                species,
                types: data.types.clone(),
                stats,
                base_ability,
                lasts,
            });
        }
        self.write_recorded_speed(pokemon, i32::from(stats.spe));
    }

    /// Sets what effects have changed of a Pokémon's types (`pokemon_types.rs`).
    pub(crate) fn write_type_change(&mut self, pokemon: PokemonId, to: TypeChange) {
        let from = self.state.pokemon(pokemon).type_change().clone();
        if from != to {
            self.state.pokemon_mut(pokemon).set_type_change(to.clone());
            self.trace_change(|battle| Change::Types {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Sets the forme a Pokémon can Mega Evolve into.
    pub(crate) fn write_can_mega(&mut self, pokemon: PokemonId, to: Option<SpeciesId>) {
        if self.state.pokemon(pokemon).can_mega_evolve() != to {
            self.state.pokemon_mut(pokemon).set_can_mega(to);
            self.trace_change(|battle| Change::CanMega {
                pokemon: battle.pokemon_ref(pokemon),
                to,
            });
        }
    }

    /// Marks a Pokémon fainted, waiting to be replaced, or takes the mark away as it's
    /// replaced (`Pokemon::set_marked_fainted`).
    pub(crate) fn write_marked_fainted(&mut self, pokemon: PokemonId, marked: bool) {
        let holder = self.state.pokemon(pokemon);
        if holder.marked_fainted() == marked && holder.status().is_none() {
            return;
        }
        self.state.pokemon_mut(pokemon).set_marked_fainted(marked);
        self.trace_change(|battle| Change::MarkedFainted {
            pokemon: battle.pokemon_ref(pokemon),
            marked,
        });
    }

    /// Takes away what lasts only while a Pokémon is on the field, as it leaves:
    /// Showdown's `clearVolatile` (`Pokemon::leave_field`). It takes away its conditions,
    /// so it takes a [`Writer`]: only `conditions/lifecycle.rs` calls it.
    pub(crate) fn write_left_field(&mut self, pokemon: PokemonId, key: Writer) {
        let shown = self.tracing().then(|| self.pokemon_ref(pokemon));
        self.state.pokemon_mut(pokemon).leave_field(key);
        if let Some(pokemon) = shown {
            self.trace_change(|_| Change::LeftField { pokemon });
        }
    }

    /// Leaves a Pokémon in its slot but off the field, as the battle ends before it
    /// switches back in (`BattleState::off_field_in_slot`).
    pub(crate) fn write_off_field_in_slot(&mut self, pokemon: PokemonId) {
        self.state.off_field_in_slot = Some(pokemon);
        if self.tracing() {
            let pokemon = self.pokemon_ref(pokemon);
            self.trace_change(|_| Change::OffFieldInSlot { pokemon });
        }
    }

    /// Sets how many moves a Pokémon has set out to use since it came in.
    pub(crate) fn write_active_move_actions(&mut self, pokemon: PokemonId, to: u16) {
        let from = self.state.pokemon(pokemon).active_move_actions();
        if from != to {
            self.state.pokemon_mut(pokemon).set_active_move_actions(to);
            self.trace_change(|battle| Change::ActiveMoveActions {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Sets how many turns a Pokémon has ended on the field since it came in.
    pub(crate) fn write_active_turns(&mut self, pokemon: PokemonId, to: u16) {
        let from = self.state.pokemon(pokemon).active_turns();
        if from != to {
            self.state.pokemon_mut(pokemon).set_active_turns(to);
            self.trace_change(|battle| Change::ActiveTurns {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Sets who has attacked a Pokémon, oldest first.
    pub(crate) fn write_attacked_by(&mut self, pokemon: PokemonId, attackers: Vec<Attacker>) {
        if self.state.pokemon(pokemon).attacked_by() == attackers.as_slice() {
            return;
        }
        let recorded = self.tracing().then(|| attackers.clone());
        self.state.pokemon_mut(pokemon).set_attacked_by(attackers);
        if let Some(attackers) = recorded {
            self.trace_change(|battle| Change::AttackedBy {
                pokemon: battle.pokemon_ref(pokemon),
                attackers,
            });
        }
    }

    /// Sets whether a Pokémon can switch out this turn.
    pub(crate) fn write_trapped(&mut self, pokemon: PokemonId, to: Trapping) {
        let from = self.state.pokemon(pokemon).trapped;
        if from != to {
            self.state.pokemon_mut(pokemon).set_trapped(to);
            self.trace_change(|battle| Change::Trapped {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }

    /// Changes what a Pokémon's player isn't told while it's the last on its side's field.
    pub(crate) fn update_unseen(&mut self, pokemon: PokemonId, change: impl FnOnce(&mut Unseen)) {
        let from = self.state.pokemon(pokemon).unseen;
        let mut to = from;
        change(&mut to);
        if from != to {
            self.state.pokemon_mut(pokemon).set_unseen(to);
            self.trace_change(|battle| Change::Unseen {
                pokemon: battle.pokemon_ref(pokemon),
                from,
                to,
            });
        }
    }
}

/// Sets the number of the state of a Pokémon's ability, item or status, for the writes
/// and for making a change again.
pub(super) const fn set_order(pokemon: &mut crate::Pokemon, of: OrderOf, to: StartOrder) {
    match of {
        OrderOf::Ability => pokemon.set_ability_order(to),
        OrderOf::Item => pokemon.set_item_order(to),
        OrderOf::Status => pokemon.set_status_order(to),
    }
}
