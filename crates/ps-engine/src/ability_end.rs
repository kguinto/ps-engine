//! An ability ending: Showdown's `singleEvent('End', ability)`, which runs the ability's
//! `onEnd` alone, with its own state.
//!
//! Showdown runs it as the ability's holder faints, loses the ability to another, given
//! by a move, an ability or a change of forme (`ability_change.rs`, `forme_change.rs`),
//! or has it suppressed by Gastro Acid (`moves/gastroacid.rs`), and also as its holder
//! switches out, or is forced out (`send_out.rs`), which Showdown marks as being called
//! back (`beingCalledBack`): most `onEnd`s return at once then. It runs even while the
//! ability is suppressed, as Showdown leaves `End` out of that check.

use crate::battle::Battle;
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, StepError, effects};

/// Why an ability ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    /// Its holder is switching out or being forced out, with HP left: Showdown's
    /// `beingCalledBack`.
    CalledBack,
    /// Anything else: its holder faints, or loses or has the ability suppressed.
    Other,
}

impl Battle<'_> {
    /// Ends a Pokémon's ability, running its `onEnd` if it has one, before the holder
    /// faints or takes another ability, or as Gastro Acid suppresses it.
    pub(crate) fn end_ability(&mut self, pokemon: PokemonId) -> Result<(), StepError> {
        self.end_ability_because(pokemon, Ending::Other)
    }

    /// Ends the ability of a Pokémon that is switching out or being forced out, with HP
    /// left, before it leaves the field.
    pub(crate) fn end_ability_called_back(&mut self, pokemon: PokemonId) -> Result<(), StepError> {
        self.end_ability_because(pokemon, Ending::CalledBack)
    }

    fn end_ability_because(&mut self, pokemon: PokemonId, ending: Ending) -> Result<(), StepError> {
        let ability = self.state.pokemon(pokemon).ability();
        let Some(end) = effects::ability(ability).and_then(|hooks| hooks.end) else {
            return Ok(());
        };
        let effect = Effect::Ability(ability);
        self.trace_handler(effect, Bearer::Pokemon(pokemon), Handler::End);
        end(self, pokemon, ending)
    }
}
