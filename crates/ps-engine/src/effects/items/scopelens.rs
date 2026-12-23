//! Scope Lens: raises its holder's critical-hit stage by one (`damage.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    modify_crit_ratio: Some(|_, _, _, ratio| ratio + 1),
    ..Hooks::NONE
};
