//! Anger Point: raises its holder's Attack as far as it goes when a critical hit lands on
//! it and leaves it with HP.
//!
//! Showdown's `onHit` for it runs once a move has hit (`one_hit.rs`), after the move's
//! own, and raises Attack by 12, which the cap makes whatever takes it to +6. Showdown
//! writes that as `-setboost|p2a: Primeape|atk|6|[from] ability: Anger Point`, naming the
//! stage it ends at, with no `-ability` line (`stat_changes.rs`). At +6 already it says
//! nothing. A hit that a substitute takes doesn't reach it.

use crate::effects::Hooks;
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    hit: Some(|battle, holder, _, crit| {
        if !crit || battle.state.pokemon(holder).hp() == 0 {
            return Ok(());
        }
        let ability = Effect::Ability(AbilityId::new("angerpoint").expect("an ability"));
        battle.boost(
            holder,
            &[(BoostStat::Atk, 12)],
            Some(holder),
            ability,
            false,
        )?;
        Ok(())
    }),
    ..Hooks::NONE
};
