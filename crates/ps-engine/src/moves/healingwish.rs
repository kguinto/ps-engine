//! Healing Wish: its user faints, and the next Pokémon to come into its slot that's hurt
//! or has a status is healed in full and cured.
//!
//! It fails, `-fail` with `[still]`, if its user's side has nobody left to bring in, as
//! Showdown's `onTryHit` asks `canSwitch`. Otherwise it puts a condition on its user's
//! slot ([`HealingWish`]), unless one is there already, and its user faints whether or not
//! it did (`status_move.rs`), with no `-fail` either way.
//!
//! The condition acts when a Pokémon comes into the slot, as Showdown's `onSwitchIn`,
//! sorted with the other effects that act then (`switch_in.rs`) at sub-order 3, before
//! entry hazards. If the Pokémon has HP left and is hurt or has a status, it's healed to
//! full and its status is cleared, as Showdown's own `heal` and `clearStatus`, so nothing
//! else is asked and no other line is written:
//! `-heal|p1b: Garchomp|183/183|[from] move: Healing Wish`. Then the condition is taken
//! away. Otherwise it stays for the next Pokémon to come in. It does the same for a
//! Pokémon moved into the slot by Ally Switch, as its `onSwap` (`swap_position.rs`).
//!
//! A swap that leaves it there, because the Pokémon moved into the slot isn't hurt and
//! has no status, or has fainted, stops it acting on Pokémon coming in, though it stays
//! on the slot: a hurt Pokémon that comes in later isn't healed, and a second Healing
//! Wish still isn't added. It still heals one moved in by a later swap. This follows
//! Showdown on purpose, though it looks like a bug there: its `swapPosition` runs
//! `onSwap` through `runEvent`, which sets the handler's state's `target` to the
//! Pokémon it runs for, so the state no longer names the side. Then `fieldEvent`, which
//! runs `onSwitchIn`, takes a state that names a Pokémon for one of that Pokémon's own
//! conditions, finds it isn't in its `volatiles`, and skips it as removed. `runEvent`
//! makes no such check, so a later swap still runs it. The state records the swap
//! ([`HealingWish::swapped`]), and `switch_in.rs` skips the condition then, after
//! sorting it with the rest as Showdown does.

use super::{MoveHooks, OwnTryHit};
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, HealingWish, SlotCondition};
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, user, _| {
        battle.can_bring_in(user.side)
    })),
    hit: |battle, _, target| {
        if let Some(slot) = battle.state.position(target) {
            let side = battle.state.side(slot.side);
            if side
                .slot_conditions(slot.slot)
                .get::<HealingWish>()
                .is_none()
            {
                let condition = SlotCondition::HealingWish(HealingWish::default());
                battle.start_slot_condition(slot, condition, None);
            }
        }
        Ok(HitOutcome::Did)
    },
};

/// What the condition on the slot does beyond acting as a Pokémon comes in: nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Its `onSwitchIn`: heals and cures a Pokémon coming into the slot, if it's hurt or has
/// a status, and then goes away.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every effect that acts as a Pokémon comes in has this signature"
)]
pub(crate) fn switch_in(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    let Some(slot) = battle.state.position(pokemon) else {
        return Ok(());
    };
    let state = battle.state.pokemon(pokemon);
    let max = state.stats().hp;
    if state.hp() == 0 || (state.hp() >= max && state.status().is_none()) {
        return Ok(());
    }
    battle.set_hp(pokemon, max);
    battle.clear_status(pokemon);
    let effect = Effect::Move(MoveId::new("healingwish").expect("a move"));
    let args = vec![
        battle.pokemon_arg(pokemon),
        Arg::Hp(battle.hp_info(pokemon)),
        Arg::from_effect(effect),
    ];
    battle.add_with_hp(pokemon, LineKind::Heal, args);
    let id = SlotCondition::HealingWish(HealingWish::default()).id();
    battle.remove_condition(At::Slot(slot, id));
    Ok(())
}

/// Its `onSwap`, for `pokemon` just moved into a slot by a swap (`swap_position.rs`): if
/// the condition is on that slot, it heals and cures `pokemon` as it would one coming in,
/// whether or not an earlier swap has stopped that ([`switch_in`]). If it's still there
/// afterwards, it no longer acts on Pokémon coming in, as Showdown's state then names
/// `pokemon` as its holder (the module doc says why).
///
/// # Errors
///
/// If the healing fails ([`switch_in`]).
pub(crate) fn swap(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    let slot = battle.state.position(pokemon).expect("it's on the field");
    let waiting = |battle: &Battle<'_>| {
        battle
            .state
            .side(slot.side)
            .slot_conditions(slot.slot)
            .get::<HealingWish>()
            .is_some()
    };
    if !waiting(battle) {
        return Ok(());
    }
    switch_in(battle, pokemon)?;
    if waiting(battle) {
        let swapped = SlotCondition::HealingWish(HealingWish { swapped: true });
        battle.change_slot_condition(slot, swapped);
    }
    Ok(())
}
