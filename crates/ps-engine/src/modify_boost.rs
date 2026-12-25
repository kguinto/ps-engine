//! The stat stages a calculation uses, which can differ from a Pokémon's own: Showdown's
//! `ModifyBoost` event, asked as a damage calculation works out the attacking and
//! defending stats (`damage/stats.rs`) and as a move's accuracy is checked
//! (`accuracy.rs`, `multiaccuracy.rs`).
//!
//! In Champions only `onAnyModifyBoost` handlers answer it, as Unaware has, found on
//! everyone on the field with HP left (`effects/abilities/`). Each is told whose stages
//! are worked out and who is using a move at whom: Showdown's `activePokemon` and
//! `activeTarget`, which a damage calculation or an accuracy check sets to the hit's user
//! and target. A handler only sets stages to 0, so the order they run in can't change
//! what they make of the stages, and Showdown's shuffle of a tie between two holders
//! needs no roll: they run in the order found, and none goes in the trace. Mold Breaker's
//! move leaves out the breakable ones, as the event runner's other events do
//! (`broken_abilities.rs`).

use crate::battle::Battle;
use crate::boosts::Boosts;
use crate::event_runner;
use crate::{Handler, PokemonId};

/// Who is using a move at whom as stages are worked out: Showdown's `activePokemon` and
/// `activeTarget`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Active {
    /// Who uses the move.
    pub user: PokemonId,
    /// Whom it's aimed at.
    pub target: PokemonId,
}

/// What an effect makes of the stages worked out for a Pokémon, called with the
/// effect's holder, that Pokémon, who is using a move at whom, and the stages, which it
/// may change.
pub(crate) type AnyModifyBoost = fn(&Battle<'_>, PokemonId, PokemonId, Active, &mut Boosts);

/// The stages a calculation uses for `pokemon`, from `boosts`, while `active` uses a
/// move at its target. They're usually the Pokémon's own, but Foul Play's attacking
/// stage is its target's, asked for its user, as Showdown's `calculateStat` asks for
/// whoever uses the stat.
pub(crate) fn modified(
    battle: &Battle<'_>,
    pokemon: PokemonId,
    mut boosts: Boosts,
    active: Active,
) -> Boosts {
    for (_, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        let found = event_runner::on_pokemon(battle, holder, Handler::AnyModifyBoost, |hooks| {
            hooks.any_modify_boost.map(|hook| (0, hook))
        });
        for handler in found {
            (handler.hook)(battle, holder, pokemon, active, &mut boosts);
        }
    }
    boosts
}

/// Whether anyone on the field but `pokemon` has an effect that could change the stages
/// worked out for it, as Unaware, for a calculation that can't say who is using a move
/// at whom yet.
pub(crate) fn anyone_else_modifies(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle.state.active().into_iter().any(|(_, holder)| {
        holder != pokemon
            && !battle.fainted(holder)
            && !event_runner::on_pokemon(battle, holder, Handler::AnyModifyBoost, |hooks| {
                hooks.any_modify_boost.map(|hook| (0, hook))
            })
            .is_empty()
    })
}
