//! Charcoal: makes its holder's Fire moves a fifth stronger (×4915/4096), before
//! Helping Hand and the terrain (`damage.rs`).

use crate::TypeName;
use crate::effects::{Hooks, ModifyStat};
use crate::modifier::Modifier;

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(ModifyStat {
        priority: 15,
        run: |_, _, hit| (hit.kind() == TypeName::Fire).then_some(Modifier::TYPE_BOOST),
    }),
    ..Hooks::NONE
};
