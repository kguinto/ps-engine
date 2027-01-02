//! Heal Pulse: heals its target by half its maximum HP, rounded up, or by three quarters
//! if its user has Mega Launcher.
//!
//! Showdown's `onHit` heals as its `heal` does (`changes.rs`), so the target's effects are
//! asked first (`try_heal.rs`), and the line names no cause: `-heal|p2a: Snorlax|200/235`.
//! Mega Launcher's three quarters is Showdown's `modify` by 0.75, rounded as a multiplier
//! of 3072/4096 is. If it heals nothing, as at full HP, it says so for the target,
//! `-fail|p2a: Snorlax|heal`, and the move doesn't fail on top of that (Showdown's
//! `NOT_FAIL`), though the target keeps no record of it (`attacked_by.rs`). It can be
//! aimed at anyone, foe or ally, and a substitute blocks it as it does any status move
//! aimed at someone else.

use super::MoveHooks;
use crate::arithmetic::Modifier;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let max = u32::from(battle.state.pokemon(target).stats().hp);
        let amount = if battle.ability_works(user, "megalauncher") {
            Modifier::of(3072).apply(max)
        } else {
            max.div_ceil(2)
        };
        let heal_pulse = Effect::Move(MoveId::new("healpulse").expect("a move"));
        if battle.heal(target, amount, (heal_pulse, user))? == 0 {
            let args = vec![battle.pokemon_arg(target), Arg::Text("heal".into())];
            battle.add(LineKind::Fail, args);
            return Ok(HitOutcome::NotFail);
        }
        Ok(HitOutcome::Did)
    },
};
