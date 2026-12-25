//! The `AfterFaint` event: what acts once the faint queue has been resolved, as Moxie
//! raises its holder's Attack for a foe its move knocked out.
//!
//! Showdown runs it once per resolution of the queue, at the end of `resolveFaints`, for
//! the last Pokémon to leave the queue, and only if the battle didn't just end. It's
//! given that Pokémon's cause, as its `faint` kept it (`faint.rs`): who made it faint, if
//! anyone is named, and the effect, and how many Pokémon were in the queue, which is what
//! Moxie raises Attack by. So when one spread move knocks out two foes, the user's Moxie
//! raises its Attack by 2, and a faint by recoil or at the end of the turn, whose effect
//! isn't a move, raises nothing.
//!
//! In Champions only the source's abilities act then (`onSourceAfterFaint`): no item or
//! condition has an `AfterFaint` handler, nor has any effect on the Pokémon that fainted
//! (`onAfterFaint`) or on anyone else. A Pokémon has one ability, so there's never a tie
//! to settle, and no roll. Showdown passes over the ability of a source that isn't on the
//! field (`ignoringAbility`), as one that fainted itself, by Explosion or in the same
//! queue: it has to have HP left. A suppressed ability is passed over too, and a
//! breakable one, as Eelevate, while a move that ignores abilities is being used by
//! someone else.

use crate::battle::Battle;
use crate::faint::Queued;
use crate::trace::Bearer;
use crate::{Handler, PokemonId, StepError, effects};

/// What an effect does once the faint queue is resolved, for its holder that made the
/// last Pokémon in it faint: Showdown's `onSourceAfterFaint`, called with the holder,
/// how many Pokémon fainted, and whether a move made the last one faint.
pub(crate) type SourceAfterFaint =
    fn(&mut Battle<'_>, PokemonId, u8, bool) -> Result<(), StepError>;

impl Battle<'_> {
    /// Runs the `AfterFaint` event for `last`, the last Pokémon to faint in a queue of
    /// `length`.
    ///
    /// # Errors
    ///
    /// If a handler returns one.
    pub(crate) fn after_faint(&mut self, last: Queued, length: usize) -> Result<(), StepError> {
        let Some(source) = last.source else {
            return Ok(());
        };
        if self.state.pokemon(source).hp() == 0 || self.state.position(source).is_none() {
            return Ok(());
        }
        // A queue holds at most every Pokémon on the field.
        let length = u8::try_from(length).expect("a short queue");
        for (effect, hooks) in effects::of(self, source) {
            if let Some(hook) = hooks.source_after_faint {
                self.trace_handler(effect, Bearer::Pokemon(source), Handler::SourceAfterFaint);
                hook(self, source, length, last.by_move)?;
            }
        }
        Ok(())
    }
}
