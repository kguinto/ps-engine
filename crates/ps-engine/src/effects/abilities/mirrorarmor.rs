//! Mirror Armor: turns drops to its holder's stats back on whoever caused them.
//!
//! Each drop that someone else causes is taken out of the change, in order, and if its
//! cause still has HP the ability is shown and the same drop is made on the cause, as a
//! change that comes with something else. A drop it turns back can't be turned back
//! again, by another Mirror Armor. A drop with no one to blame, or from its holder
//! itself, goes ahead.
//!
//! Showdown leaves a drop to a stat already at its lowest alone. Changes are capped
//! before this (`stat_changes.rs`), so such a stat is asked to drop by 0, which isn't a
//! drop.

use crate::effects::{Hooks, TryBoost};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let mirror_armor = Effect::Ability(AbilityId::new("mirrorarmor").expect("an ability"));
            let Some(source) = attempt.source else {
                return Ok(());
            };
            if source == holder || attempt.effect == mirror_armor {
                return Ok(());
            }
            let changes = std::mem::take(&mut attempt.changes);
            for (stat, change) in changes {
                if change >= 0 {
                    attempt.changes.push((stat, change));
                    continue;
                }
                if battle.state.pokemon(source).hp() > 0 {
                    let args = vec![
                        Arg::Pokemon(battle.pokemon_ref(holder)),
                        Arg::Effect(mirror_armor),
                    ];
                    battle.add(LineKind::Ability, args);
                    battle.boost(source, &[(stat, change)], Some(holder), mirror_armor, true)?;
                }
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
