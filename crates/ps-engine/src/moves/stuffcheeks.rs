//! Stuff Cheeks: its user raises its Defense by 2 and eats its berry.
//!
//! It fails loudly, `-fail|p1a: Swalot` and `[still]`, unless its user holds a berry (its
//! `onTry`, `move_checks.rs`). In Champions it can always be chosen: Champions takes away
//! the `onDisableMove` that elsewhere keeps it from being chosen without one.
//!
//! On hitting, it raises its user's Defense by 2 first. If that changes nothing, as at
//! +6, which says `-boost|p1a: Swalot|def|0`, it stops there, and the berry stays: it
//! fails quietly (Showdown's `null`), saying nothing more, but Stomping Tantrum's power
//! doubles next turn (`move_result.rs`). Otherwise the user eats the berry without its
//! effects or its foes' being asked first (Showdown's `eatItem(true)`,
//! [`Battle::force_eat_item`]), so a foe's Unnerve doesn't stop it.
//!
//! [`Battle::force_eat_item`]: crate::battle::Battle::force_eat_item

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;
use crate::{BoostStat, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let berry = battle
            .state
            .pokemon(user)
            .item()
            .is_some_and(|item| battle.patch.items[item.as_str()].is_berry == Some(true));
        (!berry).then_some(Refusal::Loud)
    }),
    try_hit: None,
    hit: |battle, user, _| {
        let id = MoveId::new("stuffcheeks").expect("a move");
        let changes = [(BoostStat::Def, 2)];
        if !battle.boost(user, &changes, Some(user), Effect::Move(id), false)? {
            return Ok(HitOutcome::Quiet);
        }
        battle.force_eat_item(user, user)?;
        Ok(HitOutcome::Nothing)
    },
};
