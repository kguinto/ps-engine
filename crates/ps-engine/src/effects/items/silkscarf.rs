//! Silk Scarf: makes its holder's Normal moves a fifth stronger (×4915/4096), at the
//! same priority as Charcoal (`damage/base_power.rs`).

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 15,
        run: |_, _, hit, _| {
            Ok((hit.kind() == Some(TypeName::Normal)).then_some(Modifier::TYPE_BOOST))
        },
    }),
    ..Hooks::NONE
};
