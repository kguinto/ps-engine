//! Steely Spirit: raises the power of Steel moves used by its holder or an ally by half,
//! as Showdown's `onAllyBasePower` at priority 22 (`damage/base_power.rs`).

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    ally_base_power: Some(BasePower {
        priority: 22,
        run: |_, _, hit, _| {
            Ok((hit.kind() == Some(TypeName::Steel)).then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};
