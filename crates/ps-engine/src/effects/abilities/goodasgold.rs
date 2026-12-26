//! Good as Gold: keeps status moves off its holder, unless it uses them itself, an
//! ally's included, such as Helping Hand.
//!
//! Showdown's `onTryHit`, before type immunity (`try_hit.rs`), saying
//! `-immune|p2a: Gholdengo|[from] ability: Good as Gold`. A status move aimed at a side
//! or the field isn't asked, so Good as Gold doesn't stop Stealth Rock or Haze; Heal Bell
//! checks for it in its own code (`moves/healbell.rs`). Mold Breaker's moves ignore it
//! (`broken_abilities.rs`).

use ps_data::MoveCategory;

use crate::effects::Hooks;
use crate::try_hit::TryHit;

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            if at.target == at.user || at.usable.category != MoveCategory::Status {
                return Ok(true);
            }
            Ok(super::keep_off(battle, at.target, "goodasgold"))
        },
    }),
    ..Hooks::NONE
};
