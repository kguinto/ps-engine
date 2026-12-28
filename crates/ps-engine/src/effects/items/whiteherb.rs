//! White Herb: used up to undo its holder's lowered stats.
//!
//! It checks whenever anyone comes in, after everything else that happens then, so it
//! undoes drops from Intimidate in the same round of switch-ins. It also checks after
//! each move, after anyone Mega Evolves, at the end of each turn, and as it's given to
//! its holder.
//!
//! Flung by Fling, it undoes the target's lowered stats in the same way, without being
//! used up ([`flung_at`]).
//!
//! Before 2026.6.17, Champions' White Herb checks after each move by adding an action to
//! the turn instead (`onAnyAfterMove` queues a `WhiteHerb` event, at order 99), for every
//! move while its holder is on the field, whether or not anything is lowered. The action
//! runs once the move's action is over, after faints and any switch a move asked for, and
//! is followed by its own check for effects that are waiting to act (`Update`), so even a
//! herb with nothing to undo changes when later rolls are made (`event_actions.rs`).

use crate::battle::Battle;
use crate::effects::{AnyHook, Hook, Hooks, Residual};
use crate::{Arg, BoostStat, LineKind, PatchId, PokemonId, StepError, Tag};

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
    any_after_move: Some(AnyHook {
        priority: 0,
        run: |battle, holder, _| {
            if battle.state.patch() < CHECKS_AT_ONCE_FROM {
                return battle.queue_herb_check(holder);
            }
            check(battle, holder)
        },
    }),
    any_after_mega: Some(AnyHook {
        priority: 0,
        run: |battle, holder, _| check(battle, holder),
    }),
    residual: Some(Residual {
        order: 29,
        sub_order: 8,
        run: check,
    }),
    ..Hooks::NONE
};

/// The first patch whose Showdown has White Herb check at once after a move, rather than
/// in an action it adds to the turn.
const CHECKS_AT_ONCE_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

/// White Herb's check queued after a move before 2026.6.17, as its action runs: Showdown's
/// `runEvent('WhiteHerb')` on the holder, which finds the herb only if the holder still
/// holds it, is on the field and doesn't ignore it (`event_actions.rs`).
pub(crate) fn queued_check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    if battle.state.pokemon(holder).hp() > 0 && battle.has_item(holder, "whiteherb") {
        check(battle, holder)?;
    }
    Ok(())
}

/// Uses the item if any of its holder's stats are lowered, setting them back to 0.
fn check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let lowered = lowered(battle, holder);
    if !lowered.is_empty() && battle.use_item(holder) {
        restore(battle, holder, lowered);
        battle.use_up_item(holder)?;
    }
    Ok(())
}

/// What a White Herb flung at a Pokémon does to it, as Showdown's `fling.effect`: sets
/// any of its lowered stats back to 0, as if it held the herb, but uses up nothing
/// (`moves/fling.rs`).
pub(crate) fn flung_at(battle: &mut Battle<'_>, target: PokemonId) {
    let lowered = lowered(battle, target);
    if !lowered.is_empty() {
        restore(battle, target, lowered);
    }
}

/// The stats of a Pokémon that are lowered.
fn lowered(battle: &Battle<'_>, pokemon: PokemonId) -> Vec<BoostStat> {
    battle
        .state
        .pokemon(pokemon)
        .boosts()
        .changed()
        .filter(|(_, stage)| *stage < 0)
        .map(|(stat, _)| stat)
        .collect()
}

/// Sets `lowered` back to 0, saying `-clearnegativeboost|p1a: Snorlax|[silent]`.
fn restore(battle: &mut Battle<'_>, pokemon: PokemonId, lowered: Vec<BoostStat>) {
    for stat in lowered {
        battle.set_boost(pokemon, stat, 0);
    }
    let line = vec![battle.pokemon_arg(pokemon), Arg::Tag(Tag::Silent, None)];
    battle.add(LineKind::ClearNegativeBoost, line);
}
