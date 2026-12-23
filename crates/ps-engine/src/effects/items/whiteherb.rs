//! White Herb: used up to undo its holder's lowered stats.
//!
//! It checks whenever anyone comes in, after everything else that happens then, so it
//! undoes drops from Intimidate in the same round of switch-ins. It also checks after
//! each move and at the end of each turn, and as it's given to its holder. It checks
//! after Mega Evolution too, which isn't ported.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks, Residual};
use crate::{Arg, LineKind, PokemonId, StepError, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    // Its own `onStart`, which runs only when it's given to its holder, as by Symbiosis
    // (`held_items.rs`): as its holder comes in, `onAnySwitchIn` runs instead.
    switch_in: Some(Hook {
        priority: 0,
        run: check,
    }),
    any_switch_in: Some(Hook {
        priority: -2,
        run: check,
    }),
    any_after_move: Some(Hook {
        priority: 0,
        run: check,
    }),
    residual: Some(Residual {
        order: 29,
        sub_order: 8,
        run: check,
    }),
    ..Hooks::NONE
};

/// Uses the item if any of its holder's stats are lowered, setting them back to 0.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let lowered: Vec<_> = battle
        .state
        .pokemon(holder)
        .boosts()
        .changed()
        .filter(|(_, stage)| *stage < 0)
        .map(|(stat, _)| stat)
        .collect();
    if !lowered.is_empty() && battle.use_item(holder) {
        for stat in lowered {
            battle.set_boost(holder, stat, 0);
        }
        let line = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::ClearNegativeBoost, line);
        battle.use_up_item(holder);
    }
    Ok(())
}
