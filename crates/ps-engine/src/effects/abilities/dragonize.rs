//! Dragonize: its holder's Normal moves become Dragon moves, with about a fifth more power, as
//! `normal_type_change.rs` says.

use super::normal_type_change::{BASE_POWER_PRIORITY, MODIFY_TYPE_PRIORITY, boost, change_normal};
use crate::TypeName;
use crate::effects::{BasePower, Hooks};
use crate::modify_type::ModifyType;

pub(super) const HOOKS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: MODIFY_TYPE_PRIORITY,
        run: |_, _, usable| change_normal(usable, "dragonize", TypeName::Dragon),
    }),
    base_power: Some(BasePower {
        priority: BASE_POWER_PRIORITY,
        run: |_, _, hit, _| Ok(boost(hit, "dragonize")),
    }),
    ..Hooks::NONE
};
