//! Overcoat: keeps powder moves, such as Spore and Stun Spore, off its holder,
//! and makes it immune to powder and to a sandstorm's harm.
//!
//! Keeping a move off is Showdown's `onTryHit`, at priority 1, before type immunity
//! (`try_hit.rs`), saying `-immune|p2a: Forretress|[from] ability: Overcoat`. It leaves
//! out a move its holder aims at itself, and a Grass type, which is immune to powder
//! moves anyway, a step later and with a plain `-immune` (`hit_immunity.rs`). The rest is
//! its `onImmunity` (`status_immunity.rs`): no sandstorm damage at the end of the turn,
//! and no status from Effect Spore. Mold Breaker's moves ignore the first
//! (`broken_abilities.rs`); a sandstorm and Effect Spore aren't moves.

use ps_data::MoveFlag;

use crate::TypeName;
use crate::effects::Hooks;
use crate::status_immunity::{Immunity, ImmunityTo};
use crate::try_hit::TryHit;

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 1,
        run: |battle, _, at| {
            if !at.usable.data.flags.contains(&MoveFlag::Powder)
                || at.target == at.user
                || battle
                    .state
                    .pokemon(at.target)
                    .types()
                    .contains(&TypeName::Grass)
            {
                return Ok(true);
            }
            Ok(super::keep_off(battle, at.target, "overcoat"))
        },
    }),
    immunity: Some(Immunity {
        priority: 0,
        run: |_, _, _, to| matches!(to, ImmunityTo::Sandstorm | ImmunityTo::Powder),
    }),
    ..Hooks::NONE
};
