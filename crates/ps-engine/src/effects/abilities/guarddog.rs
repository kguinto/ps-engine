//! Guard Dog: its holder can't be forced out, and Intimidate raises its Attack instead
//! of lowering it.
//!
//! Against a move such as Roar or Dragon Tail it acts as Suction Cups does, saying so with
//! `-activate` (`drag.rs`). Against Intimidate, it takes the drop to Attack out of the
//! change and raises Attack by 1 instead, as an ability's change of its holder's own
//! stats: the ability is shown first. A stat already at -6 is asked to drop by 0
//! (`stat_changes.rs`), which it leaves alone. Other drops go ahead.

use crate::effects::{Hooks, TryBoost};
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    drag_out: Some(|battle, holder| {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(guard_dog()),
        ];
        battle.add(LineKind::Activate, args);
        false
    }),
    try_boost: Some(TryBoost {
        priority: 2,
        run: |battle, holder, attempt| {
            let intimidate = AbilityId::new("intimidate").expect("an ability");
            if attempt.effect != Effect::Ability(intimidate) {
                return Ok(());
            }
            let before = attempt.changes.len();
            attempt
                .changes
                .retain(|&(stat, change)| stat != BoostStat::Atk || change == 0);
            if attempt.changes.len() < before {
                battle.boost(
                    holder,
                    &[(BoostStat::Atk, 1)],
                    Some(holder),
                    guard_dog(),
                    false,
                )?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

fn guard_dog() -> Effect {
    Effect::Ability(AbilityId::new("guarddog").expect("an ability"))
}
