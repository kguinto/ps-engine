//! Metronome: starts its condition on its holder as it comes in, which counts the times
//! in a row it uses the same move and strengthens its attacks by the count
//! (`conditions/metronome.rs`). Showdown keeps the count on the condition, not the item.

use crate::battle::Battle;
use crate::conditions::{Metronome, Volatile};
use crate::effects::{Hook, Hooks};
use crate::{PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: start,
    }),
    ..Hooks::NONE
};

/// Starts the condition, with nothing counted, unless it's there already.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn start(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    if battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<Metronome>()
        .is_none()
    {
        battle.start_volatile(holder, Volatile::Metronome(Metronome::default()), None);
    }
    Ok(())
}
