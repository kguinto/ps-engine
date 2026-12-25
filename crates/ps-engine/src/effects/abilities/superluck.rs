//! Super Luck: raises its holder's critical-hit stage by one, as Scope Lens does
//! (`damage/crit.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    modify_crit_ratio: Some(|_, _, _, ratio| ratio + 1),
    ..Hooks::NONE
};
