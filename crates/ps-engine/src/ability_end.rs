//! An ability ending: Showdown's `singleEvent('End', ability)`, which runs the ability's
//! `onEnd` alone, with its own state.
//!
//! Showdown runs it as the ability's holder faints (`faint.rs`) or loses the ability to
//! another (`changes.rs`), and also as its holder switches out. Every ported `onEnd`
//! returns at once on a switch-out (Showdown's `beingCalledBack`), so the engine doesn't
//! run it then: an ability ported later that acts as its holder switches out needs that
//! call added. It runs even while the ability is suppressed, as Showdown leaves `End` out
//! of that check.
//!
//! Showdown runs it too as a change of forme gives its holder another ability
//! (`forme_change.rs`). The engine doesn't yet: no Pokémon that can change forme there
//! has an ability with an `onEnd` of its own, unless it copied one with Trace first.

use crate::battle::Battle;
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, effects};

impl Battle<'_> {
    /// Ends a Pokémon's ability, running its `onEnd` if it has one, before the holder
    /// leaves the field or takes another ability.
    pub(crate) fn end_ability(&mut self, pokemon: PokemonId) {
        let ability = self.state.pokemon(pokemon).ability();
        let Some(end) = effects::ability(ability).and_then(|hooks| hooks.end) else {
            return;
        };
        let effect = Effect::Ability(ability);
        self.trace_handler(effect, Bearer::Pokemon(pokemon), Handler::End);
        end(self, pokemon);
    }
}
