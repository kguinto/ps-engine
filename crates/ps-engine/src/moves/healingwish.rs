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
                let condition = SlotCondition::HealingWish(HealingWish {});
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
    let id = SlotCondition::HealingWish(HealingWish {}).id();
    battle.remove_condition(At::Slot(slot, id));
    Ok(())
}
