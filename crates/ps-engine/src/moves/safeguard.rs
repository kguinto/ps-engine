//! Safeguard: for 5 turns, this one included, foes can't give its user's side a status.
//!
//! It's a condition on the side, which fails if the side already has it. While it's
//! there, a status from someone else isn't given, once the target's types and current
//! status have been checked, as Showdown's `onSetStatus` (`changes.rs`,
//! `side_effects.rs`): a status move says so (`-activate|p1a: Alakazam|move: Safeguard`),
//! a side effect says nothing. A Pokémon's own status isn't stopped. It counts down in
//! step 26 of the end of the turn, with its sub-order 3, and says so when it ends.
//!
//! Showdown lets a foe's move with Infiltrator through it, which stops the battle as
//! unported, and also stops confusion and Yawn with it; neither is ported.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Safeguard, SideCondition};
use crate::{AbilityId, PokemonId, StepError};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let safeguard = SideCondition::Safeguard(Safeguard {});
        Ok(battle.start_side_condition_saying(user.side, safeguard, TURNS))
    },
};

/// What the condition does beyond stopping statuses.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 3,
        run: None,
        unported: None,
    }),
    end: Some(super::side_condition::end),
    no_copy: false,
    drag_out: None,
};

/// Whether Safeguard on the target's side stops a status from `source`, as its
/// `onSetStatus`.
///
/// # Errors
///
/// If a foe's Infiltrator would let the status through, which isn't ported.
pub(crate) fn stops(
    battle: &Battle<'_>,
    target: PokemonId,
    source: PokemonId,
) -> Result<bool, StepError> {
    let side = battle.state.side(target.side).conditions();
    if side.get::<Safeguard>().is_none() || source == target {
        return Ok(false);
    }
    let infiltrator = AbilityId::new("infiltrator").expect("an ability");
    if source.side != target.side && battle.state.pokemon(source).ability() == infiltrator {
        return Err(StepError::Unported(
            "ability: Infiltrator through Safeguard".into(),
        ));
    }
    Ok(true)
}
