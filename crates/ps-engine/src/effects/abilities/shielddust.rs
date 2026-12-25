//! Shield Dust: attacks' side effects on its holder don't happen.
//!
//! Showdown's `onModifySecondaries`, run by the event runner before the side effects are
//! rolled (`side_effects.rs`), keeps only those on the attacker, such as Flame Charge's
//! raising its Speed. Those taken away aren't rolled. Behind a substitute it isn't asked,
//! as Showdown has no target there. Mold Breaker gets past it (`broken_abilities.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    modify_secondaries: Some(|_, _, _, effects| {
        effects.retain(|effect| effect.self_.is_some());
        Ok(())
    }),
    ..Hooks::NONE
};
