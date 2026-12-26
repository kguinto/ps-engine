//! What Quick Guard and Wide Guard share: guards that protect their user's whole side
//! from some moves for the rest of the turn.
//!
//! Each works only if someone still has to act this turn, as its `onTry`, so it fails
//! loudly otherwise: `-fail|p1a: Machamp` and `[still]` (`move_checks.rs`). Unlike
//! Protect, it doesn't roll against the counter (`conditions/stall.rs`), but it starts
//! the counter or lengthens its odds all the same, as its `onHitSide`. The guard is then
//! a condition on the side for the turn, which says so as
//! `-singleturn|p1a: Machamp|Quick Guard`, naming its user, and ends saying nothing. If
//! the side has the guard already, as when a partner used it first this turn, nothing
//! is said, but Showdown still runs `onHitSide`, whose answer, `true` as it gives none,
//! counts as the move working: so the counter still grows, and the move doesn't fail.
//!
//! Its condition stops a move it guards against at a Pokémon on its side, as Showdown's
//! `onTryHit` at priority 4, the same as Psychic Terrain's: the event runner keeps the
//! side's before the field's (`try_hit.rs`). A move without Protect's flag gets through
//! (`moves/protect.rs`). It says `-activate|p1b: Snorlax|move: Wide Guard`, naming the
//! Pokémon it kept the move from, and ends a rampage of the move's user that has just
//! begun. It leaves Dragon Darts' targeting as it is, unlike Protect, but Dragon Darts
//! has neither raised priority nor more than one target.

use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionKind, ConditionResidual, SideCondition};
use crate::status_guards::Refusal;
use crate::try_hit::MoveAtTarget;
use crate::{Arg, Effect, LineKind, PokemonId, StepError, Visibility};

/// What a guard's condition does beyond stopping moves: it lasts until the end of the
/// turn, counting down with the default order and a side's sub-order, and ends saying
/// nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: None,
        sub_order: 4,
        run: None,
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// A guard's `onTry`: it fails loudly if nobody else has to act this turn.
pub(super) fn try_use(battle: &mut Battle<'_>, _: PokemonId) -> Option<Refusal> {
    (!battle.will_act()).then_some(Refusal::Loud)
}

/// Starts a guard on its user's side, saying so, unless the side has it already, then
/// starts the counter or lengthens its odds either way.
pub(super) fn start(battle: &mut Battle<'_>, user: PokemonId, guard: SideCondition) {
    if !battle
        .state
        .side(user.side)
        .conditions()
        .contains(guard.id())
    {
        let effect = guard.effect();
        battle.start_side_condition(user.side, guard, Some(1));
        let args = vec![battle.pokemon_arg(user), Arg::Effect(effect)];
        battle.add(LineKind::SingleTurn, args);
    }
    battle.add_stall(user);
}

/// Stops a move a guard guards against at a Pokémon on its side, unless the move gets
/// through, saying so. It says whether the move goes on.
///
/// # Errors
///
/// As [`protect::gets_through`](super::protect::gets_through).
pub(super) fn stop(
    battle: &mut Battle<'_>,
    at: &MoveAtTarget<'_>,
    guard: Effect,
) -> Result<bool, StepError> {
    if super::protect::gets_through(battle, at, true)? {
        return Ok(true);
    }
    battle.add_activate(at.target, Arg::Effect(guard));
    crate::conditions::lockedmove::reset_by_protect(battle, at.user);
    Ok(false)
}
