//! Water Compaction: raises its holder's Defense by two stages whenever a Water attack
//! hurts it.
//!
//! The attacker causes the change, as Showdown's `boost` takes it from the event.

use crate::effects::{DamagingHit, Hooks};
use crate::{BoostStat, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            super::raise_when_hit(
                battle,
                holder,
                hit,
                Some(&[TypeName::Water]),
                &[(BoostStat::Def, 2)],
                "watercompaction",
            )
        },
    }),
    ..Hooks::NONE
};
