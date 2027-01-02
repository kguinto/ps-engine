//! Wish: at the end of the next turn, heals whoever is then in its user's slot by half
//! its user's maximum HP.
//!
//! It puts a condition on its user's slot ([`Wish`]), keeping half its user's maximum HP,
//! rounded down, and Showdown's turn count, which starts at 0 and wraps at 256. It fails,
//! `-fail` with `[still]`, if the slot has one already. A Wish used when the count is 255
//! never heals, which a hint says, as it says when such a stuck Wish makes another fail.
//! Before patch 2026.9.9, Showdown's condition has no `onRestart`, so the second hint
//! isn't there.
//!
//! The condition acts at step 4 of the end of the turn, ordered by the Speed of whoever
//! is in the slot. Once the count has passed the one it kept, it's taken away and heals
//! whoever is in the slot, unless that Pokémon has fainted, as Showdown's `heal` with the
//! Pokémon as its own healer, so its effects are asked first (`try_heal.rs`). The line
//! names the Wish's user: `-heal|p1a: Pikachu|110/110|[from] move: Wish|[wisher] Vaporeon`.
//! Nothing is said if it heals nothing, as at full HP.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::conditions::{
    At, ConditionHooks, ConditionKind, ConditionResidual, SlotCondition, Wish,
};
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, Handler, LineKind, MoveId, PatchId, Position, StepError, Tag};

/// Showdown's turn count, in 8 bits, at which a Wish never heals.
const STUCK: u16 = 255;

/// The first patch whose Showdown gives the condition an `onRestart`, with its hint.
const RESTART_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let Some(slot) = battle.state.position(target) else {
            return Ok(HitOutcome::Failed);
        };
        let bearer = Bearer::Slot(slot);
        let side = battle.state.side(slot.side);
        if let Some(waiting) = side.slot_conditions(slot.slot).get::<Wish>().copied() {
            if battle.state.patch() < RESTART_FROM {
                return Ok(HitOutcome::Failed);
            }
            battle.trace_handler(effect(), bearer, Handler::Restart);
            if waiting.starting_turn == STUCK {
                hint(
                    battle,
                    "A previous Wish is stuck on this slot and will never resolve.",
                );
            }
            return Ok(HitOutcome::Failed);
        }
        let starting_turn = turn_count(battle);
        let state = Wish {
            source: user,
            hp: battle.state.pokemon(user).stats().hp / 2,
            starting_turn,
        };
        battle.start_slot_condition(slot, SlotCondition::Wish(state), None);
        battle.trace_handler(effect(), bearer, Handler::Start);
        if starting_turn == STUCK {
            let turn = battle.state.turn();
            let text =
                format!("In Gen 8+, Wish will never resolve when used on the {turn}th turn.");
            hint(battle, text);
        }
        Ok(HitOutcome::Did)
    },
};

/// What the condition on the slot does: it acts at step 4 of the end of the turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(4),
        sub_order: 3,
        run: Some(|battle, bearer| match bearer {
            Bearer::Slot(position) => residual(battle, position),
            _ => unreachable!("Wish's condition is on a slot"),
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

fn id() -> MoveId {
    MoveId::new("wish").expect("Wish is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

/// Showdown's `getOverflowedTurnCount`: the turns before this one, in 8 bits.
fn turn_count(battle: &Battle<'_>) -> u16 {
    battle.state.turn().wrapping_sub(1) % 256
}

fn hint(battle: &mut Battle<'_>, text: impl Into<std::borrow::Cow<'static, str>>) {
    battle.add(LineKind::Hint, vec![Arg::Text(text.into())]);
}

/// Its `onResidual`: once the turn count has passed the one it kept, takes the condition
/// away, and heals whoever is in the slot, as its `onEnd`.
fn residual(battle: &mut Battle<'_>, slot: Position) -> Result<(), StepError> {
    let side = battle.state.side(slot.side);
    let Some(state) = side.slot_conditions(slot.slot).get::<Wish>().copied() else {
        return Ok(());
    };
    if turn_count(battle) <= state.starting_turn {
        return Ok(());
    }
    battle.remove_condition(At::Slot(slot, SlotCondition::Wish(state).id()));
    battle.trace_handler(effect(), Bearer::Slot(slot), Handler::End);
    let target = battle
        .state
        .at(slot)
        .expect("every slot has a Pokémon in battle");
    if battle.fainted(target) {
        return Ok(());
    }
    let cause = (HealedBy::MoveCondition(id()), target);
    if battle.heal_quietly(target, u32::from(state.hp), cause)? > 0 {
        let wisher = battle.state.pokemon(state.source).name().to_owned();
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Hp(battle.hp_info(target)),
            Arg::from_effect(effect()),
            Arg::Tag(Tag::Wisher, Some(Box::new(Arg::Text(wisher.into())))),
        ];
        battle.add_with_hp(target, LineKind::Heal, args);
    }
    Ok(())
}
