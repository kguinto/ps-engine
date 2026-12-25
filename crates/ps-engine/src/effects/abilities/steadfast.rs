//! Steadfast: raises its holder's Speed by one stage each time it flinches.
//!
//! Its `onFlinch` runs after the `cant` line (`conditions/flinch.rs`). Showdown's `boost`
//! there has no source, as the `Flinch` event has none, and says so with the ability:
//! `-ability|p1a: Lucario|Steadfast|boost`, then `-boost`.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    flinch: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let effect = Effect::Ability(AbilityId::new("steadfast").expect("an ability"));
            battle.boost(holder, &[(BoostStat::Spe, 1)], None, effect, false)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
