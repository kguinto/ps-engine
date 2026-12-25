//! Toxic Boost: doubles the power of its holder's physical moves while it's poisoned or
//! badly poisoned, at priority 19.
//!
//! That's Champions' own `onBasePower`, in place of the base game's half again. The
//! Showdown each earlier patch is checked against has only the base game's, but no
//! Pokémon can have Toxic Boost before patch 2026.12.2, in which Zangoose, its only
//! holder, arrived, so only Champions' is ported.

use ps_data::{MoveCategory, StatusId};

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 19,
        run: |battle, _, hit, _| {
            let poisoned = matches!(
                battle.state.pokemon(hit.user).status(),
                Some(StatusId::Psn | StatusId::Tox)
            );
            let physical = hit.usable.data.category == MoveCategory::Physical;
            Ok((poisoned && physical).then_some(Modifier::DOUBLE))
        },
    }),
    ..Hooks::NONE
};
