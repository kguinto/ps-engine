//! Big Root: its holder heals 30% more from draining, and from Ingrain.
//!
//! Showdown's `onTryHeal` (priority 1) chains a multiplier of 5324/4096 into the heal
//! (`try_heal.rs`) when it comes from draining (`drain_and_recoil.rs`) or Ingrain, and
//! would for Leech Seed, Aqua Ring and Strength Sap, which aren't ported. The multiplier
//! is applied once all the event's handlers have answered, so the target's Liquid Ooze
//! hurts by the HP before it.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, TryHeal};
use crate::try_heal::HealChange;

/// The heals Showdown lets Big Root strengthen.
const ROOTED: [&str; 5] = ["drain", "leechseed", "ingrain", "aquaring", "strengthsap"];

pub(super) const HOOKS: Hooks = Hooks {
    try_heal: Some(TryHeal {
        priority: 1,
        run: |_, _, healing| {
            let rooted = ROOTED.contains(&healing.by.effect().name().as_str());
            Ok(rooted.then_some(HealChange::Chain(Modifier::of(5324))))
        },
    }),
    ..Hooks::NONE
};
