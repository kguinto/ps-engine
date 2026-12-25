//! Safeguard: for 5 turns, this one included, foes can't give its user's side a status.
//!
//! It's a condition on the side, which fails if the side already has it. It counts down
//! in step 26 of the end of the turn, with its sub-order 3, and says so when it ends.
//!
//! While it's there, it refuses, quietly, a status that anyone else gives a Pokémon on
//! the side, unless it comes from Yawn's drowsiness, and confusion and Yawn's drowsiness
//! likewise: Showdown's `onSetStatus` and `onTryAddVolatile`, run by the event runner.
//! They come last among the effects asked, after the Pokémon's and the terrain's
//! (`status_guards.rs`). It says
//! `-activate|p1a: Alakazam|move: Safeguard` only for a move with no side effects, or
//! a status Synchronize passes on.
//!
//! Showdown lets a foe's move with Infiltrator through it, which stops the battle as
//! unported.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Safeguard, SideCondition};
use crate::effects::Hooks;
use crate::set_status::plain_move;
use crate::status_guards::{Attempt, Refusal, Starting};
use crate::{AbilityId, Arg, Effect, MoveId, PokemonId, StepError};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let safeguard = SideCondition::Safeguard(Safeguard {});
        Ok(battle.start_side_condition_saying(user.side, safeguard, Some(TURNS)))
    },
};

/// What the condition does beyond stopping statuses.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 3,
        run: None,
        unported: None,
    }),
    end: Some(super::side_condition::end),
    no_copy: false,
    visibility: Visibility::Log,
};

/// Whether Safeguard on the target's side would stop something `source` starts on it.
///
/// # Errors
///
/// If a foe's Infiltrator would let the status through, which isn't ported.
fn stops(battle: &Battle<'_>, target: PokemonId, source: PokemonId) -> Result<bool, StepError> {
    let side = battle.state.side(target.side).conditions();
    if side.get::<Safeguard>().is_none() || source == target {
        return Ok(false);
    }
    let infiltrator = AbilityId::new("infiltrator").expect("an ability");
    if source.side != target.side && battle.state.pokemon(source).ability() == infiltrator {
        return Err(StepError::Unported(
            "ability: Infiltrator through Safeguard".into(),
        ));
    }
    Ok(true)
}

/// What the condition does as a status or condition is about to start on a Pokémon on
/// its side: Showdown's `onSetStatus` and `onTryAddVolatile`, run by the event runner
/// (`status_guards.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    set_status: Some(|battle, _, attempt| refuses(battle, attempt, !attempt.by_yawn())),
    try_add_volatile: Some(|battle, _, attempt| {
        let kept_off = matches!(attempt.what, Starting::Volatile("confusion" | "yawn"));
        refuses(battle, attempt, kept_off)
    }),
    ..Hooks::NONE
};

/// Whether Safeguard on the target's side refuses what's starting, if it's something
/// Safeguard keeps off, saying so if it does.
///
/// # Errors
///
/// If a foe's Infiltrator would let it through, which isn't ported.
fn refuses(
    battle: &mut Battle<'_>,
    attempt: &Attempt,
    kept_off: bool,
) -> Result<Option<Refusal>, StepError> {
    if !kept_off || !stops(battle, attempt.target, attempt.source)? {
        return Ok(None);
    }
    // Showdown names Synchronize, which passes a status on, beside moves.
    if plain_move(battle, attempt.effect) || attempt.effect == synchronize() {
        let effect = Effect::Move(MoveId::new("safeguard").expect("a move"));
        battle.add_activate(attempt.target, Arg::Effect(effect));
    }
    Ok(Some(Refusal::Quiet))
}

fn synchronize() -> Effect {
    Effect::Ability(AbilityId::new("synchronize").expect("an ability"))
}
