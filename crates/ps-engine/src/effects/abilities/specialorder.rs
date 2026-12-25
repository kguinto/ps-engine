//! Special Order: raises its holder's Special Attack by 1 as it comes in, or as it takes
//! the ability by Mega Evolving, as Tatsugiri does. It's Showdown's `onStart`, run with
//! the other abilities that act then, and the ability is shown before the stat goes up:
//! `-ability|p1a: Tatsugiri|Special Order|boost`, then `-boost|p1a: Tatsugiri|spa|1`. A
//! stat that can't go higher says nothing.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let order = Effect::Ability(AbilityId::new("specialorder").expect("an ability"));
            battle.boost(holder, &[(BoostStat::Spa, 1)], Some(holder), order, false)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
