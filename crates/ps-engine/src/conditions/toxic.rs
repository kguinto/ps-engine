//! Toxic poison, the status condition (`tox`), which hurts more each turn.
//!
//! In step 9 of the end of each turn its stage goes up by one, to at most 15, and its
//! holder loses that many sixteenths of its maximum HP (a sixteenth being at least 1).
//! The log names the damage as poison's: `-damage|p2a: Snorlax|206/235 tox|[from] psn`.
//! The stage starts at 0, and goes back to 0 when its holder comes in again
//! (`conditions/status_operations.rs`). Poison and Steel types can't be poisoned
//! (`type_chart.rs`), nor a Pokémon with Immunity (`side_effects.rs`).

use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::conditions::Status;
use crate::effects::Residual;
use crate::id::status_condition;
use crate::{Effect, PokemonId, StatusId};

/// The highest its stage goes.
const MOST: u8 = 15;

/// What it does at the end of the turn, with Showdown's order there.
pub(crate) const RESIDUAL: Residual = Residual {
    order: 9,
    sub_order: 0,
    run: |battle, holder| {
        hurt(battle, holder);
        Ok(())
    },
};

fn hurt(battle: &mut Battle<'_>, holder: PokemonId) {
    battle.update_status(holder, |status| {
        if let Status::Toxic(toxic) = status {
            toxic.stage = (toxic.stage + 1).min(MOST);
        }
    });
    let pokemon = battle.state.pokemon(holder);
    let Some(Status::Toxic(toxic)) = pokemon.status_condition() else {
        return;
    };
    let amount = hp_share(pokemon.stats().hp, 1, 16) * u32::from(toxic.stage);
    let effect = Effect::Condition(status_condition(StatusId::Psn));
    battle.damage(holder, amount, Some((effect, holder)));
}
