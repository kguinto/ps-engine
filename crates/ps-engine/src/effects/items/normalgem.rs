//! Normal Gem: used up as its holder's Normal attack is about to hit a target other than
//! itself, to make that attack 30% stronger (×5325/4096). It starts Showdown's `gem`
//! condition on the holder for the rest of the turn (`conditions/gem.rs`), which gives
//! the boost before Helping Hand and the terrain (`damage/base_power.rs`).
//!
//! It's used up in Showdown's `onSourceTryPrimaryHit` (priority 0, `try_primary_hit.rs`)
//! for the first target of a spread move, so the boost goes to every target, and for
//! each hit of a multi-hit move only the first uses it. Showdown also skips the Pledge
//! moves, which aren't in Champions.

use ps_data::MoveCategory;

use crate::battle::Battle;
use crate::conditions::{Gem, Volatile};
use crate::damage::Hit;
use crate::effects::Hooks;
use crate::try_primary_hit::{Struck, TryPrimaryHit};
use crate::{PokemonId, StepError, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    source_try_primary_hit: Some(TryPrimaryHit {
        priority: 0,
        run: use_gem,
    }),
    ..Hooks::NONE
};

fn use_gem(battle: &mut Battle<'_>, holder: PokemonId, hit: &Hit<'_>) -> Result<Struck, StepError> {
    if hit.target == holder
        || hit.usable.data.category == MoveCategory::Status
        || hit.kind() != Some(TypeName::Normal)
        || !battle.use_gem(holder, hit.usable.id)
    {
        return Ok(Struck::Target);
    }
    battle.use_up_item(holder)?;
    // It lasts until the end of the turn. Showdown doesn't start it again if it's there
    // already, which takes a second gem in one turn.
    if battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<Gem>()
        .is_none()
    {
        battle.start_volatile(holder, Volatile::Gem(Gem {}), Some(1));
    }
    Ok(Struck::Target)
}
