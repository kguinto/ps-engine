//! White Herb: used up to undo its holder's lowered stats.
//!
//! It checks whenever anyone comes in, after everything else that happens then, so it
//! undoes drops from Intimidate in the same round of switch-ins. It also checks after
//! Mega Evolution, after each move and at the end of each turn, which come with turns.

use crate::effects::{Hook, Hooks};
use crate::{Arg, LineKind, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    any_switch_in: Some(Hook {
        priority: -2,
        run: |battle, holder| {
            let lowered: Vec<_> = battle
                .state
                .pokemon(holder)
                .boosts()
                .changed()
                .filter(|(_, stage)| *stage < 0)
                .map(|(stat, _)| stat)
                .collect();
            if !lowered.is_empty() && battle.use_item(holder) {
                let boosts = battle.state.pokemon_mut(holder).boosts_mut();
                for stat in lowered {
                    boosts.set(stat, 0);
                }
                let line = vec![
                    Arg::Pokemon(battle.pokemon_ref(holder)),
                    Arg::Tag(Tag::Silent, None),
                ];
                battle.add(LineKind::ClearNegativeBoost, line);
                battle.state.pokemon_mut(holder).use_up_item();
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
