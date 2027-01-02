//! Spikes: sets spikes on the foes' side, up to three layers, which hurt each Pokémon on
//! the ground that comes onto it, for good.
//!
//! It's a condition on the side. Each layer says `-sidestart` with the move's bare name,
//! and used again with three layers there, it fails: Showdown's `onSideStart` and
//! `onSideRestart`. Ceaseless Edge lays a layer the same way (`moves/ceaselessedge.rs`).
//! It's aimed at the foes' side (`targets.rs`), so it can't miss, and a substitute doesn't
//! stop it.
//!
//! A Pokémon that comes onto the side and is on the ground (`grounded.rs`) loses an
//! eighth of its maximum HP for one layer, a sixth for two, or a quarter for three,
//! rounded down and at least 1, as Showdown's `onSwitchIn` works it out in 24ths. The
//! line names it as `[from] Spikes`, and Magic Guard keeps it away, as from any damage
//! that isn't a move's. It acts with the other effects of Pokémon coming in
//! (`switch_in.rs`). Showdown keeps Heavy-Duty Boots' holder out of their way too, but
//! Champions has no Heavy-Duty Boots.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionKind, SideCondition, Spikes};
use crate::grounded::Grounded;
use crate::moves::HitOutcome;
use crate::{Arg, LineKind, MoveId, PokemonId, SideId, StepError};

/// The most layers there can be.
const MOST: u8 = 3;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| Ok(HitOutcome::from(lay(battle, target.side))),
};

/// What the condition does beyond hurting Pokémon coming in: nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Lays a layer of spikes on a side and says so, unless it has three already. Says
/// whether it did.
pub(crate) fn lay(battle: &mut Battle<'_>, side: SideId) -> bool {
    let layers = battle
        .state
        .side(side)
        .conditions()
        .get::<Spikes>()
        .map(|spikes| spikes.layers);
    let spikes = SideCondition::Spikes(Spikes {
        layers: layers.map_or(1, |layers| layers + 1),
    });
    match layers {
        None => battle.start_side_condition(side, spikes.clone(), None),
        Some(layers) if layers >= MOST => return false,
        Some(_) => battle.change_side_condition(side, spikes.clone()),
    }
    battle.add(
        LineKind::SideStart,
        vec![Arg::Side(side), Arg::BareEffect(spikes.effect())],
    );
    true
}

/// Hurts a Pokémon on the ground coming onto the side.
///
/// # Errors
///
/// If something that would change the damage is unported, or a roll can't be made.
pub(crate) fn switch_in(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    if battle.grounded(pokemon) != Grounded::Yes {
        return Ok(());
    }
    let layers = battle
        .state
        .side(pokemon.side)
        .conditions()
        .get::<Spikes>()
        .map_or(1, |spikes| spikes.layers);
    let max = u32::from(battle.state.pokemon(pokemon).stats().hp);
    let amount = hp_share(max, share(layers), 24);
    let id = MoveId::new("spikes").expect("a move");
    battle.damage_by_move_condition(pokemon, amount, id)?;
    Ok(())
}

/// How many 24ths of its maximum HP a Pokémon loses to this many layers: Showdown's
/// `damageAmounts`.
const fn share(layers: u8) -> u32 {
    match layers {
        0 | 1 => 3,
        2 => 4,
        _ => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::share;
    use crate::arithmetic::hp_share;

    #[test]
    fn takes_more_with_each_layer() {
        assert_eq!(hp_share(183_u32, share(1), 24), 22);
        assert_eq!(hp_share(183_u32, share(2), 24), 30);
        assert_eq!(hp_share(183_u32, share(3), 24), 45);
        assert_eq!(hp_share(1_u32, share(1), 24), 1);
    }
}
