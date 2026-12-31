//! Unseen Fist and Piercing Drill, which Champions makes the same: their holder's contact
//! moves get through Protect and the rest of its family, and the guards on a side, Quick
//! Guard and Wide Guard, at a quarter of the damage.
//!
//! Champions drops Unseen Fist's own `onModifyMove`, which took Protect's flag off the
//! move, and gives it Piercing Drill's `onHitProtect` instead: as a protection checks
//! whether a move gets through (`moves/protect.rs`), a move that makes contact, as
//! `onModifyMove` handlers such as Long Reach's leave it, does. The protection says
//! nothing, and doesn't punish the move as Spiky Shield would; the target is noted in the
//! move's hit data with the ability (Showdown's `bypassProtect`). Each hit on that target
//! is then multiplied by a quarter after the final modifiers, and says
//! `-ability|p1a: Golurk|Unseen Fist`, then `-zbroken|p2a: Snorlax`, the line for a
//! Z-Move breaking through, after any `-crit` (`damage.rs`). A move that doesn't make
//! contact is stopped as usual. Gastro Acid stops the ability, as Showdown's `runEvent`
//! skips a suppressed ability.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    hit_protect: Some(|_, _, at| at.usable.contact),
    ..Hooks::NONE
};
