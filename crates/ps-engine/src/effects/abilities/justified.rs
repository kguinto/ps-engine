//! Justified: raises its holder's Attack by one stage whenever a Dark attack hurts it.
//!
//! The attacker causes the change, as Showdown's `boost` takes it from the event, and
//! the line shows the ability: `-ability|p2a: Lucario|Justified|boost`.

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
                Some(&[TypeName::Dark]),
                &[(BoostStat::Atk, 1)],
                "justified",
            )
        },
    }),
    ..Hooks::NONE
};
