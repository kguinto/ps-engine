//! Burn, the status condition (`brn`).
//!
//! A burned Pokémon's physical attacks do half damage, unless it has Guts (`damage.rs`),
//! and it loses a sixteenth of its maximum HP, at least 1, in step 10 of the end of each
//! turn: `-damage|p2a: Snorlax|221/235 brn|[from] brn`. Fire types can't be burned
//! (`type_chart.rs`).

use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::Residual;
use crate::id::status_condition;
use crate::{Effect, PokemonId, StatusId};

/// What it does at the end of the turn, with Showdown's order there. A status's
/// sub-order is 0, so it acts before its holder's ability and item.
pub(crate) const RESIDUAL: Residual = Residual {
    order: 10,
    sub_order: 0,
    run: |battle, holder| {
        hurt(battle, holder);
        Ok(())
    },
};

fn hurt(battle: &mut Battle<'_>, holder: PokemonId) {
    let max = battle.state.pokemon(holder).stats().hp;
    let effect = Effect::Condition(status_condition(StatusId::Brn));
    battle.damage(holder, hp_share(max, 1, 16), Some((effect, holder)));
}
