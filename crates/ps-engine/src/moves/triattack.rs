//! Tri Attack: a 1 in 5 chance to burn, paralyze or freeze its target.
//!
//! The chance is an ordinary side effect's (`t1:p1a:triattack:p2a:effect`). When it
//! comes up, its code picks one of the three at random (`t1:p1a:triattack:p2a:status`)
//! and tries to give it, as Showdown's `trySetStatus`: nothing is said if the target
//! already has a status or can't have that one. Burn and freeze aren't ported, so the
//! battle stops if either would start.

use super::AttackHooks;
use crate::side_effects;
use crate::{Pick, Question, RollValue, StatusId};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        let list = [StatusId::Brn, StatusId::Par, StatusId::Frz]
            .map(|status| RollValue::Pick(Pick::Status(status)));
        let name = hit.roll(battle, Question::Status);
        let RollValue::Pick(Pick::Status(status)) = battle.dice.sample(name, &list)? else {
            unreachable!("only statuses are listed");
        };
        side_effects::give_status(battle, hit, status)
    }),
    ..AttackHooks::NONE
};
