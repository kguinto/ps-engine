//! Dire Claw: in Champions, a 3 in 10 chance to poison, paralyze or put its target to
//! sleep, where Showdown's other formats have 1 in 2.
//!
//! The chance is an ordinary side effect's (`t1:p1a:direclaw:p2a:effect`). When it comes
//! up, its code picks one of the three at random (`t1:p1a:direclaw:p2a:status`) and tries
//! to give it, as Showdown's `trySetStatus`: nothing is said if the target already has a
//! status or can't have that one (`side_effects.rs`). Unlike Spore's, the sleep it gives
//! doesn't name the move: Showdown names the side effect as its cause, which isn't a
//! move.
//!
//! In the Showdown each patch before 2026.6.17 is checked against, Champions' own code
//! says so for a target that already has a status, after the pick: `-fail|p2a:
//! Snorlax|par` if it's the status picked, `-fail|p2a: Snorlax` if not.

use super::AttackHooks;
use crate::side_effects;
use crate::{Arg, LineKind, PatchId, StatusId};

/// The first patch whose Showdown says nothing for a target that already has a status.
const QUIET_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

const STATUSES: [StatusId; 3] = [StatusId::Psn, StatusId::Par, StatusId::Slp];

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        let had = battle.state.pokemon(hit.target).status();
        let Some(had) = had.filter(|_| battle.state.patch() < QUIET_FROM) else {
            return side_effects::give_random_status(battle, hit, STATUSES);
        };
        let picked = side_effects::random_status(battle, hit, STATUSES)?;
        let mut args = vec![battle.pokemon_arg(hit.target)];
        if picked == had {
            let id = crate::id::status_condition(had);
            args.push(Arg::Text(id.as_str().into()));
        }
        battle.add(LineKind::Fail, args);
        Ok(())
    }),
    ..AttackHooks::NONE
};
