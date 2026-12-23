//! Speed Boost: raises its holder's Speed by one stage at the end of each turn, except
//! the turn it came in.

use crate::effects::{Hooks, Residual};
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 28,
        sub_order: 2,
        run: |battle, holder| {
            if battle.state.pokemon(holder).active_turns() > 0 {
                let effect = Effect::Ability(AbilityId::new("speedboost").expect("an ability"));
                battle.boost(holder, &[(BoostStat::Spe, 1)], Some(holder), effect, false)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
