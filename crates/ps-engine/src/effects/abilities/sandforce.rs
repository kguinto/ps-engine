//! Sand Force: raises the power of its holder's Rock, Ground and Steel moves by 30% in a
//! sandstorm, and keeps the sandstorm from hurting it (`field_countdown.rs`).

use crate::effects::{BasePower, Hooks};
use crate::modifier::Modifier;
use crate::{ConditionId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, _, hit, _| {
            let sandstorm = ConditionId::new("sandstorm").expect("a condition");
            let sand = battle.state.weather().is_some_and(|w| w.id == sandstorm);
            let kind = matches!(
                hit.kind(),
                TypeName::Rock | TypeName::Ground | TypeName::Steel
            );
            (sand && kind).then_some(Modifier::of(5325))
        },
    }),
    ..Hooks::NONE
};
