//! Charcoal: makes its holder's Fire moves a fifth stronger (×4915/4096), before
//! Helping Hand and the terrain (`damage/base_power.rs`).

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 15,
        run: |_, _, hit, _| Ok((hit.kind() == Some(TypeName::Fire)).then_some(Modifier::TYPE_BOOST)),
    }),
    ..Hooks::NONE
};
