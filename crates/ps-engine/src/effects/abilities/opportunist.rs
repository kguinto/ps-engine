//! Opportunist: copies the raises a foe's stats get, once the moment that raised them is
//! over.
//!
//! Showdown's `onFoeAfterBoost` (`after_boost.rs`) notes each foe's raises in the
//! ability's state ([`CurrentAbilityState::Opportunist`], `copied_boosts.rs`), even a
//! change with none, which leaves the state there with nothing in it. Then whichever
//! comes first of `onAnySwitchIn` (priority -3), `onAnyAfterMove`, `onAnyAfterMega` and
//! `onResidual` (order 29) makes them, as the ability's own change: `-ability|p1a:
//! Espathra|Opportunist|boost`, then a line for each stat that moves, and none for a stat
//! already as high as it goes, and forgets them. A state with nothing in it is made too,
//! which changes nothing and says nothing.

use crate::battle::Battle;
use crate::copied_boosts;
use crate::effects::{AnyHook, Hook, Hooks, Residual};
use crate::{AbilityId, CopiedBoosts, CurrentAbilityState, Effect, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    foe_after_boost: Some(|battle, holder, attempt| {
        if copied_boosts::to_copy(attempt) {
            let mut copied = copied(battle, holder).unwrap_or_default();
            copied.note(attempt);
            battle.write_ability_state(holder, CurrentAbilityState::Opportunist { copied });
        }
        Ok(())
    }),
    any_switch_in: Some(Hook {
        priority: -3,
        run: make,
    }),
    any_after_move: Some(AnyHook {
        priority: 0,
        run: |battle, holder, _| make(battle, holder),
    }),
    any_after_mega: Some(AnyHook {
        priority: 0,
        run: |battle, holder, _| make(battle, holder),
    }),
    residual: Some(Residual {
        order: 29,
        sub_order: 7,
        run: make,
    }),
    ..Hooks::NONE
};

/// Makes the raises copied, if the ability has seen a foe's stats change since it last
/// made them, and forgets them.
fn make(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(copied) = copied(battle, holder) else {
        return Ok(());
    };
    let opportunist = Effect::Ability(AbilityId::new("opportunist").expect("an ability"));
    battle.boost(holder, copied.changes(), Some(holder), opportunist, false)?;
    battle.write_ability_state(holder, CurrentAbilityState::None);
    Ok(())
}

/// The raises the ability has copied and not yet made, if it has seen a foe's stats change
/// since it last made them.
fn copied(battle: &Battle<'_>, holder: PokemonId) -> Option<CopiedBoosts> {
    match battle.state.pokemon(holder).ability_state {
        CurrentAbilityState::Opportunist { copied } => Some(copied),
        _ => None,
    }
}
