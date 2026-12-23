//! Safeguard: keeps statuses, confusion and Yawn off its user's side for 5 turns, this
//! one included.
//!
//! It's a condition on the side, which fails if the side already has it. It counts down
//! in step 26 of the end of the turn, with its sub-order 3, and says so when it ends.
//! Showdown lets Persistent make it last 7 turns; no Pokémon in Champions has it.
//!
//! While it lasts, Showdown's `SetStatus` and `TryAddVolatile` for it refuse a status
//! that anyone gives a Pokémon on the side, other than itself, unless it comes from Yawn
//! running out, and confusion and Yawn likewise (`status_guards.rs`). It says
//! `-activate|p2a: Snorlax|move: Safeguard` only for a move with no side effects. A
//! move from a Pokémon with Infiltrator would get past it, but Infiltrator isn't ported.
//! It refuses quietly, so a move it stops doesn't say `-fail` as well.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Safeguard, SideCondition};
use crate::set_status::plain_move;
use crate::status_guards::{Attempt, Refusal, Starting};
use crate::trace::Holding;
use crate::{Arg, Effect, Handler, LineKind, MoveId};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let side = battle.state.side(user.side);
        if side.conditions().get::<Safeguard>().is_some() {
            return Ok(false);
        }
        let condition = SideCondition::Safeguard(Safeguard {});
        battle.start_side_condition(user.side, condition, Some(TURNS));
        let args = vec![Arg::Side(user.side), Arg::Text("Safeguard".into())];
        battle.add(LineKind::SideStart, args);
        Ok(true)
    },
};

/// What the condition does.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 3,
        run: None,
        unported: None,
    }),
    end: Some(end),
};

fn end(battle: &mut Battle<'_>, on: Holding, _: Effect) {
    if let Holding::Side(side) = on {
        let args = vec![Arg::Side(side), Arg::Text("Safeguard".into())];
        battle.add(LineKind::SideEnd, args);
    }
}

/// Whether Safeguard on the target's side refuses what's starting, saying so if it does.
pub(crate) fn refuses(battle: &mut Battle<'_>, attempt: &Attempt) -> Option<Refusal> {
    let side = attempt.target.side;
    battle.state.side(side).conditions().get::<Safeguard>()?;
    if attempt.target == attempt.source {
        return None;
    }
    let refused = match attempt.what {
        Starting::Status(_) => !attempt.by_yawn(),
        Starting::Volatile(id) => id == "confusion" || id == "yawn",
    };
    if !refused {
        return None;
    }
    let handler = if matches!(attempt.what, Starting::Status(_)) {
        Handler::SetStatus
    } else {
        Handler::TryAddVolatile
    };
    let effect = Effect::Move(MoveId::new("safeguard").expect("a move"));
    battle.trace_handler(effect, Holding::Side(side), handler);
    if plain_move(battle, attempt.effect) {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(attempt.target)),
            Arg::Effect(effect),
        ];
        battle.add(LineKind::Activate, args);
    }
    Some(Refusal::Quiet)
}
