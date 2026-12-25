//! Stakeout: doubles its holder's attacking stat against a target that came in this
//! turn, which hasn't yet been through the end of a turn on the field (Showdown's
//! `activeTurns` of 0).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(DOUBLE),
    modify_spa: Some(DOUBLE),
    ..Hooks::NONE
};

const DOUBLE: ModifyStat = ModifyStat {
    priority: 5,
    run: |battle, _, hit| {
        let new = battle.state.pokemon(hit.target).active_turns() == 0;
        Ok(new.then_some(Modifier::DOUBLE))
    },
};
