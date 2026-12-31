//! Beak Blast: an attack that goes late in the turn, and burns whoever touches its user
//! while it heats up its beak.
//!
//! Before any move is used in the turn, it starts a condition on its user that says
//! `-singleturn|p1a: Toucannon|move: Beak Blast` (`priority_charge.rs`). While it's
//! there, an attack that makes contact with its holder and hits it burns the attacker,
//! caused by the holder, as Showdown's `trySetStatus`: the condition's `onHit`, in the
//! `Hit` event (`one_hit.rs`). An attack that a substitute takes doesn't hit it.
//! Showdown names no cause, so it takes the condition, which isn't a move
//! ([`burns_as_condition`]). So an effect that stops the burn, as Safeguard on the
//! attacker's side does, stops it silently: such an effect says so only when the cause
//! is a move with no side effects.
//!
//! Once its user has used it, the move's own `onAfterMove` takes the condition away
//! (`after_move.rs`), silently. Otherwise it ends at the end of the turn, also silently,
//! as when something stops its user moving: Showdown's `onMoveAborted` for it is only a
//! comment. Beyond that it's an ordinary attack, at priority -3. Instruct fails on a
//! Pokémon that has the condition (`moves/instruct.rs`).
//!
//! It also holds the state struct [`BeakBlast`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use super::AttackHooks;
use crate::Visibility;
use crate::after_move::AfterMove;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StatusId};

/// Its id, as the move's and the condition's.
pub(crate) const ID: &str = "beakblast";

fn id() -> MoveId {
    MoveId::new(ID).expect("Beak Blast is a move")
}

/// The attack itself has nothing beyond its data: what it does is in its condition.
pub(super) const HOOKS: AttackHooks = AttackHooks::NONE;

/// What the condition does beyond burning: it lasts until the end of the turn, and ends
/// saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: an attack that makes
/// contact with its holder burns the attacker.
pub(crate) const EVENTS: Hooks = Hooks {
    hit: Some(|battle, holder, hit, _| {
        if hit.usable.contact {
            let effect = Effect::Move(id());
            battle.try_set_status(hit.user, StatusId::Brn, holder, effect)?;
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// The move's own `onAfterMove`: its user's condition goes, silently.
pub(crate) const MOVE_EVENTS: Hooks = Hooks {
    after_move: Some(AfterMove {
        priority: 0,
        run: |battle, user, _| {
            battle.remove_condition(At::Volatile(user, ID));
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// Whether `effect` is Beak Blast's condition burning, which Showdown takes as the
/// condition, not the move, as it names no cause: Showdown's `this.effect`.
pub(crate) fn burns_as_condition(effect: Effect) -> bool {
    effect == Effect::Move(id())
}

/// Starts the condition on the user before any move is used, as Showdown's
/// `priorityChargeCallback`, and says so.
pub(super) fn charge(battle: &mut Battle<'_>, user: PokemonId) {
    battle.start_volatile(user, Volatile::BeakBlast(BeakBlast {}), Some(1));
    let args = vec![
        battle.pokemon_arg(user),
        Arg::KindedEffect(Effect::Move(id())),
    ];
    battle.add(LineKind::SingleTurn, args);
}

/// Whether a Pokémon is waiting to use Beak Blast this turn, which Instruct asks.
pub(crate) fn waiting(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<BeakBlast>()
        .is_some()
}

/// Beak Blast's condition's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BeakBlast {}
