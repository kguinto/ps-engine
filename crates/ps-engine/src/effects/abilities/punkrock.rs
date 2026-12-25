//! Punk Rock: raises the power of its holder's sound moves by 30%, at priority 7, and
//! halves the damage of sound moves used on it, as a final modifier
//! (`damage/final_modifiers.rs`). Mold Breaker ignores the second half.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks, ModifyDamage};
use ps_data::MoveFlag;

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 7,
        run: |_, _, hit, _| Ok(super::flagged(hit, MoveFlag::Sound).then_some(Modifier::of(5325))),
    }),
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, hit, _| Ok(super::flagged(hit, MoveFlag::Sound).then_some(Modifier::HALF)),
    }),
    ..Hooks::NONE
};
