//! Helpers for building the arguments of log lines, so lines are written one way.
//!
//! A Pokémon is named as it is now, and a cause is `[from]` an effect, with `[of]` the
//! Pokémon whose it was when that isn't the one it happened to. The rule for `[of]` is
//! Showdown's `damage` and `heal`: it names the source when that's someone else, and
//! `damage` also names an ability's holder when it's the target itself (`[from] ability:
//! Rough Skin|[of] p2a: Garchomp`, but `[from] Recoil` alone). Lines that always name
//! the source, such as an ability starting weather, build the tags from [`Arg::from_effect`]
//! and [`Arg::of`] directly.

use crate::battle::Battle;
use crate::{Arg, LineKind, PokemonId};

impl Battle<'_> {
    /// A Pokémon as a line's argument: [`Arg::Pokemon`] of [`Battle::pokemon_ref`].
    pub(crate) fn pokemon_arg(&self, id: PokemonId) -> Arg {
        Arg::Pokemon(self.pokemon_ref(id))
    }

    /// The tags that say what changed a Pokémon's HP: `[from] cause`, and `[of] source`
    /// when `source` isn't `target`, or when `names_own` says the line names a source
    /// even then (an ability does as it damages its own holder).
    pub(crate) fn cause_tags(
        &self,
        cause: Arg,
        source: PokemonId,
        target: PokemonId,
        names_own: bool,
    ) -> Vec<Arg> {
        let mut tags = vec![Arg::from_arg(cause)];
        if source != target || names_own {
            tags.push(Arg::of(self.pokemon_arg(source)));
        }
        tags
    }

    /// Says a Pokémon's action or an effect failed: `-fail|pokemon`.
    pub(crate) fn add_fail(&mut self, pokemon: PokemonId) {
        let args = vec![self.pokemon_arg(pokemon)];
        self.add(LineKind::Fail, args);
    }

    /// Says an attack had no effect on a Pokémon: `-immune|pokemon`.
    pub(crate) fn add_immune(&mut self, pokemon: PokemonId) {
        let args = vec![self.pokemon_arg(pokemon)];
        self.add(LineKind::Immune, args);
    }

    /// Says an effect did something to a Pokémon: `-activate|pokemon|what`.
    pub(crate) fn add_activate(&mut self, pokemon: PokemonId, what: Arg) {
        let args = vec![self.pokemon_arg(pokemon), what];
        self.add(LineKind::Activate, args);
    }

    /// Says a volatile condition started on a Pokémon: `-start|pokemon|what`.
    pub(crate) fn add_start(&mut self, pokemon: PokemonId, what: Arg) {
        let args = vec![self.pokemon_arg(pokemon), what];
        self.add(LineKind::VolatileStart, args);
    }

    /// Says a Pokémon couldn't move, and why: `cant|pokemon|why`.
    pub(crate) fn add_cant(&mut self, pokemon: PokemonId, why: Arg) {
        let args = vec![self.pokemon_arg(pokemon), why];
        self.add(LineKind::Cant, args);
    }
}
