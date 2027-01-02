//! Stealth Rock: sets sharp rocks on the foes' side, which hurt each Pokémon that comes
//! onto it, for good.
//!
//! It's a condition on the side, which fails if the side already has it. It's aimed at
//! the foes' side (`targets.rs`), so it can't miss, and a substitute doesn't stop it.
//!
//! Each Pokémon that comes onto the side loses an eighth of its maximum HP, doubled or
//! halved for each step of how well a Rock move does against its types, rounded down
//! and at least 1, as Showdown's `onSwitchIn`: half its HP for one weak twice over. The
//! line names it as `[from] Stealth Rock`. It acts with the other effects of Pokémon
//! coming in (`switch_in.rs`). Showdown keeps Heavy-Duty Boots' holder out of its way,
//! but Champions has no Heavy-Duty Boots.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, SideCondition, StealthRock};
use crate::moves::HitOutcome;
use crate::{MoveId, PokemonId, StepError, TypeName, type_chart};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let rocks = SideCondition::StealthRock(StealthRock {});
        Ok(HitOutcome::from(battle.start_side_condition_saying(
            target.side,
            rocks,
            None,
        )))
    },
};

/// What the condition does beyond hurting Pokémon coming in: nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Hurts a Pokémon coming onto the side.
pub(crate) fn switch_in(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    let holder = battle.state.pokemon(pokemon);
    let steps =
        type_chart::effectiveness(battle.patch, TypeName::Rock, &holder.types()).clamp(-6, 6);
    let amount = share(u32::from(holder.stats().hp), steps);
    let id = MoveId::new("stealthrock").expect("a move");
    battle.damage_by_move_condition(pokemon, amount, id)?;
    Ok(())
}

/// An eighth of `max`, doubled or halved for each step, rounded down and at least 1.
fn share(max: u32, steps: i8) -> u32 {
    if steps >= 0 {
        hp_share(max, 1 << steps, 8)
    } else {
        hp_share(max, 1, 8 << -steps)
    }
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn takes_an_eighth_scaled_by_effectiveness() {
        assert_eq!(share(235, 0), 29);
        assert_eq!(share(153, 2), 76);
        assert_eq!(share(160, -1), 10);
        assert_eq!(share(160, -2), 5);
        assert_eq!(share(1, 0), 1);
    }
}
