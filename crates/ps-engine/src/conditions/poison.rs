//! Poison, the status condition (`psn`).
//!
//! A poisoned Pokémon loses an eighth of its maximum HP, at least 1, in step 9 of the
//! end of each turn, with toxic poison: `-damage|p2a: Snorlax|206/235 psn|[from] psn`.
//! Unlike toxic poison, it never grows. Poison and Steel types can't be poisoned
//! (`type_chart.rs`) unless the poisoner has Corrosion (`set_status.rs`), nor can a
//! Pokémon with Immunity (`effects/abilities/immunity.rs`).

use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::Residual;
use crate::id::status_condition;
use crate::{Effect, PokemonId, StatusId, StepError};

/// What it does at the end of the turn, with Showdown's order there. A status's
/// sub-order is 0, so it acts before its holder's ability and item.
pub(crate) const RESIDUAL: Residual = Residual {
    order: 9,
    sub_order: 0,
    run: hurt,
};

fn hurt(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let max = battle.state.pokemon(holder).stats().hp;
    let effect = Effect::Condition(status_condition(StatusId::Psn));
    battle.damage(holder, hp_share(max, 1, 8), Some((effect, holder)))?;
    Ok(())
}
