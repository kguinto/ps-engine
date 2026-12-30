//! Focus Punch: an attack that fails if its user is hit by an attack before it's used.
//!
//! Before any move is used in the turn, it starts a condition on its user that lasts
//! until the end of the turn and says `-singleturn|p1a: Conkeldurr|move: Focus Punch`
//! (`priority_charge.rs`). An attack that hits the user while it's there makes it lose
//! focus: Showdown's `onHit`, in the `Hit` event (`one_hit.rs`). A status move, and an
//! attack that a substitute takes, don't set it off; an attack that does no damage does.
//! The condition also keeps its holder from flinching (`onTryAddVolatile`,
//! `status_guards.rs`), quietly.
//!
//! As its user goes to use it, once nothing else has stopped the move (`BeforeMove`), a
//! user that lost focus says `cant|p1a: Conkeldurr|Focus Punch|Focus Punch` and the move
//! fails, taking no PP: Showdown's `beforeMoveCallback` (`use_move.rs`). Otherwise it's
//! an ordinary attack. Instruct fails on a Pokémon that has the condition
//! (`moves/instruct.rs`).
//!
//! It also holds the state struct [`FocusPunch`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use ps_data::MoveCategory;
use serde::{Deserialize, Serialize};

use super::AttackHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::status_guards::{Refusal, Starting};
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

/// Its id, as the move's and the condition's.
pub(crate) const ID: &str = "focuspunch";

fn id() -> MoveId {
    MoveId::new(ID).expect("Focus Punch is a move")
}

/// The attack itself has nothing beyond its data: what it does is in its condition and
/// its `beforeMoveCallback` ([`lost_focus`]).
pub(super) const HOOKS: AttackHooks = AttackHooks::NONE;

/// What the condition does beyond losing focus: it lasts until the end of the turn, and
/// ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: an attack that hits
/// its holder makes it lose focus, and its holder can't flinch.
pub(crate) const EVENTS: Hooks = Hooks {
    hit: Some(|battle, holder, hit, _| {
        if hit.usable.category != MoveCategory::Status {
            battle.update_volatile(holder, ID, |volatile| {
                if let Volatile::FocusPunch(state) = volatile {
                    state.lost_focus = true;
                }
            });
        }
        Ok(())
    }),
    try_add_volatile: Some(|_, _, attempt| {
        Ok((attempt.what == Starting::Volatile("flinch")).then_some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};

/// Starts the condition on the user before any move is used, as Showdown's
/// `priorityChargeCallback`, and says so.
pub(super) fn charge(battle: &mut Battle<'_>, user: PokemonId) {
    let condition = Volatile::FocusPunch(FocusPunch { lost_focus: false });
    battle.start_volatile(user, condition, Some(1));
    let args = vec![
        battle.pokemon_arg(user),
        Arg::KindedEffect(Effect::Move(id())),
    ];
    battle.add(LineKind::SingleTurn, args);
}

/// Showdown's `beforeMoveCallback`: whether the user lost focus, which stops Focus Punch,
/// saying so.
pub(super) fn lost_focus(battle: &mut Battle<'_>, user: PokemonId) -> bool {
    let lost = battle
        .state
        .pokemon(user)
        .volatiles()
        .get::<FocusPunch>()
        .is_some_and(|state| state.lost_focus);
    if lost {
        let args = vec![
            battle.pokemon_arg(user),
            Arg::MoveCondition(id()),
            Arg::Effect(Effect::Move(id())),
        ];
        battle.add(LineKind::Cant, args);
    }
    lost
}

/// Whether a Pokémon is waiting to use Focus Punch this turn, which Instruct asks.
pub(crate) fn waiting(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<FocusPunch>()
        .is_some()
}

/// Focus Punch's state: whether its holder was hit, which Showdown keeps as
/// `effectState.lostFocus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FocusPunch {
    /// Whether an attack hit its holder.
    #[serde(rename = "lostFocus")]
    pub lost_focus: bool,
}
