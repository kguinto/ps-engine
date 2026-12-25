//! Shell Armor: its holder can't take a critical hit, as with Battle Armor
//! (`battlearmor.rs`), whose `onCriticalHit: false` it shares. It's breakable, too.

use super::battlearmor::NO_CRITICAL_HIT;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    critical_hit: Some(NO_CRITICAL_HIT),
    ..Hooks::NONE
};
