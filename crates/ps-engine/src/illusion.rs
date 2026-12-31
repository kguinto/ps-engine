//! Illusion's disguise: a Pokémon that comes in looking like another of its side's, in
//! everything the log says about it, until the disguise breaks. The ability itself, which
//! breaks it, is `effects/abilities/illusion.rs`.
//!
//! As the holder comes in, before its `switch` or `drag` line (Showdown's
//! `onBeforeSwitchIn`), it takes the look of the last Pokémon in its side's lineup that
//! hasn't fainted, of those after its own place there. The lineup has those on the field
//! first, so the holder on the left can look like its partner on the right, but not the
//! other way round, and one with nobody left after it looks like itself.
//!
//! While it's disguised, every line names it with the other's name, as Showdown's
//! `toString` does, and its `switch` line shows the other's species, gender and whether
//! it's shiny, with its own level and HP. That's [`Battle::pokemon_ref`]'s `looks_like`.
//! Its player's request still shows it as itself, as Showdown's does. The disguise is
//! kept in the ability's state ([`CurrentAbilityState::Illusion`]), since it lasts no
//! longer: leaving the field, fainting or a change of ability ends both. Before patch
//! 2026.12.2, Showdown's `clearVolatile` left the disguise in place as its holder left
//! the field, and `onBeforeSwitchIn` dropped it as the holder came back in, so a line
//! naming the holder while it's off the field, as Heal Bell's `-curestatus` does, names
//! the one it looked like: on those patches the disguise is kept through leaving the
//! field ([`Battle::leave_field`]). A holder that is disguised, or one disguised as the
//! target, makes Transform fail (`transform.rs`). Elsewhere what the foe is shown counts
//! for what it's told: a foe's trap is warned of by the species it looks like
//! (`trap_warning.rs`), its real types are shown as the turn starts if the one it looks
//! like was shown others (`set_type.rs`), and Prankster's hint is given whatever its
//! types (`hit_immunity.rs`).
//!
//! Showdown skips the Pokémon it would look like if the holder has Terastallized and
//! that one is Ogerpon or Terapagos; Champions has neither, nor Terastallization.

use crate::battle::Battle;
use crate::{AbilityId, Arg, CurrentAbilityState, Effect, LineKind, PatchId, PokemonId};

/// The first patch whose Showdown drops the disguise as its holder leaves the field.
const DROPPED_ON_LEAVING_FROM: PatchId = PatchId {
    year: 2026,
    month: 12,
    day: 2,
};

impl Battle<'_> {
    /// Who a Pokémon looks like while Illusion disguises it, or `None` if it isn't
    /// disguised.
    pub(crate) fn disguise(&self, pokemon: PokemonId) -> Option<PokemonId> {
        match self.state.pokemon(pokemon).ability_state {
            CurrentAbilityState::Illusion { looks_like } => Some(looks_like),
            _ => None,
        }
    }

    /// Disguises a Pokémon coming in, if its ability is Illusion and works, as the last
    /// in its side's lineup after it that hasn't fainted: Showdown's `onBeforeSwitchIn`,
    /// run before its `switch` line.
    pub(crate) fn disguise_coming_in(&mut self, pokemon: PokemonId) {
        if !self.ability_works(pokemon, "illusion") {
            return;
        }
        // Before 2026.12.2 a disguise kept off the field is dropped only now.
        self.drop_disguise(pokemon);
        let lineup = self.state.side(pokemon.side).lineup();
        let Some(place) = lineup.iter().position(|&index| index == pokemon.index) else {
            return;
        };
        let look = lineup[place + 1..]
            .iter()
            .rev()
            .map(|&index| PokemonId {
                side: pokemon.side,
                index,
            })
            .find(|&other| !self.fainted(other));
        if let Some(look) = look {
            self.write_ability_state(pokemon, CurrentAbilityState::Illusion { looks_like: look });
        }
    }

    /// Breaks a Pokémon's disguise, if it has one, saying `replace` with what it really
    /// is, then `-end … Illusion`: Illusion's `onEnd`, which does nothing for a holder
    /// that is switching out.
    pub(crate) fn break_disguise(&mut self, pokemon: PokemonId) {
        if self.disguise(pokemon).is_none() {
            return;
        }
        self.write_ability_state(pokemon, CurrentAbilityState::None);
        let shown = self.pokemon_ref(pokemon);
        self.add(
            LineKind::Replace,
            vec![Arg::Pokemon(shown), Arg::Details(shown)],
        );
        let illusion = Effect::Ability(AbilityId::new("illusion").expect("an ability"));
        let args = vec![Arg::Pokemon(shown), Arg::BareEffect(illusion)];
        self.add(LineKind::VolatileEnd, args);
    }

    /// The disguise a Pokémon leaving the field keeps while it's off it: none from patch
    /// 2026.12.2, its disguise before then. [`Battle::leave_field`] takes it before the
    /// Pokémon loses its ability's state, and gives it back afterwards with
    /// [`Battle::keep_disguise_off_field`].
    pub(crate) fn disguise_kept_off_field(&self, pokemon: PokemonId) -> Option<PokemonId> {
        if self.state.patch() >= DROPPED_ON_LEAVING_FROM {
            return None;
        }
        self.disguise(pokemon)
    }

    /// Gives a Pokémon that has left the field back the disguise it keeps off it, if any
    /// ([`Battle::disguise_kept_off_field`]).
    pub(crate) fn keep_disguise_off_field(&mut self, pokemon: PokemonId, look: Option<PokemonId>) {
        if let Some(look) = look {
            self.write_ability_state(pokemon, CurrentAbilityState::Illusion { looks_like: look });
        }
    }

    /// Drops a Pokémon's disguise without a word, as it faints: Illusion's `onFaint`,
    /// which `faint.rs` runs for every Pokémon that faints. Only a Pokémon whose Illusion
    /// works can be disguised, and nothing suppresses an ability without breaking the
    /// disguise, so Showdown's check that the ability works can't matter.
    pub(crate) fn drop_disguise(&mut self, pokemon: PokemonId) {
        if self.disguise(pokemon).is_none() {
            return;
        }
        self.write_ability_state(pokemon, CurrentAbilityState::None);
    }
}
