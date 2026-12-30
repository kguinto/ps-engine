//! Abilities that do nothing for a while: Showdown's `ignoringAbility`, and its
//! `hasAbility`, which asks it.
//!
//! In Champions an ability is suppressed while its holder is under Gastro Acid
//! (`moves/gastroacid.rs`), unless it can't be suppressed (`cantsuppress`, as Disguise).
//! Showdown's `hasAbility` and `ignoringAbility` also treat an ability as doing nothing
//! for a Pokémon that isn't active (`Battle::is_active`): off the field, which only
//! checks made in place can meet, as the event runner reaches only Pokémon on it, or
//! fainted and still in its slot, as a Future Sight user is when its attack lands.
//! Showdown leaves a suppressed ability's handlers out of every event but its `End`
//! (`ability_end.rs`), so the event runner passes it over, as it does an ability a move
//! ignores (`broken_abilities.rs`), and a new one given to a suppressed Pokémon doesn't
//! start (`ability_change.rs`). Effects that check for an ability in place, as Guts's
//! holder isn't weakened by its burn, ask [`Battle::ability_works`], which is Showdown's
//! `hasAbility`: a move's Mold Breaker doesn't change it, unlike [`Battle::has_ability`].
//!
//! An ability marked `notransform`, as Hunger Switch, is also suppressed while its
//! holder has transformed (`transform.rs`), even one that can't be suppressed otherwise.
//! Showdown's Neutralizing Gas changes this too, and isn't ported; the item Ability
//! Shield isn't in Champions.

use ps_data::AbilityFlag;

use crate::PokemonId;
use crate::battle::Battle;
use crate::moves::gastroacid;

impl Battle<'_> {
    /// Whether a Pokémon on the field has its ability suppressed: it has transformed and
    /// the ability is marked `notransform`, or it's under Gastro Acid and the ability can
    /// be suppressed.
    pub(crate) fn ability_suppressed(&self, holder: PokemonId) -> bool {
        let pokemon = self.state.pokemon(holder);
        let ability = pokemon.ability();
        if pokemon.transformed() && self.ability_has(ability, AbilityFlag::Notransform) {
            return true;
        }
        gastroacid::has(self, holder) && !self.ability_has(ability, AbilityFlag::Cantsuppress)
    }

    /// Whether a Pokémon has an ability and it isn't suppressed, as Showdown's
    /// `hasAbility`: it's active ([`Battle::is_active`]), so on the field, not fainted and
    /// not revived in its slot and waiting there to switch back in, and not under Gastro
    /// Acid. `id` is the ability's id, compared as text.
    pub(crate) fn ability_works(&self, holder: PokemonId, id: &str) -> bool {
        self.state.pokemon(holder).ability().as_str() == id
            && self.is_active(holder)
            && !self.ability_suppressed(holder)
    }
}

#[cfg(test)]
mod tests {
    use crate::battle::Battle;
    use crate::{Position, Rolls, sample_battle};

    // No Champions battle can show this yet: a waiting Pokémon's own ally is the one
    // that revived it, and has moved, and a foe's check of its ability in place, as
    // Parting Shot's for Mirror Armor, needs a bench to switch to that the waiting side
    // has used up.
    #[test]
    fn an_ability_does_nothing_for_a_pokemon_waiting_in_its_slot() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let holder = battle.state.at(Position::P1B).expect("on the field");
        assert!(battle.ability_works(holder, "honeygather"));
        battle.inactive_in_slot = vec![holder];
        assert!(!battle.ability_works(holder, "honeygather"));
    }
}
