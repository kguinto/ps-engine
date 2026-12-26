//! Telepathy: keeps its allies' attacks off its holder, such as a partner's Earthquake.
//!
//! Showdown's `onTryHit`, before type immunity (`try_hit.rs`): an attack (not a status
//! move) by an ally stops there, saying `-activate|p1b: Oranguru|ability: Telepathy`.
//! Mold Breaker's moves ignore it (`broken_abilities.rs`).

use ps_data::MoveCategory;

use crate::effects::Hooks;
use crate::try_hit::TryHit;
use crate::{AbilityId, Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            if at.target == at.user
                || at.target.side != at.user.side
                || at.usable.category == MoveCategory::Status
            {
                return Ok(true);
            }
            let ability = AbilityId::new("telepathy").expect("an ability");
            battle.add_activate(at.target, Arg::Effect(Effect::Ability(ability)));
            Ok(false)
        },
    }),
    ..Hooks::NONE
};
