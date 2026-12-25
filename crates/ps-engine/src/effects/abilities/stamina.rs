//! Stamina: raises its holder's Defense by one stage whenever an attack hurts it, even
//! by 0 HP.
//!
//! The attacker causes the change, as Showdown's `boost` takes it from the event.

use crate::BoostStat;
use crate::effects::{DamagingHit, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            super::raise_when_hit(battle, holder, hit, None, &[(BoostStat::Def, 1)], "stamina")
        },
    }),
    ..Hooks::NONE
};
