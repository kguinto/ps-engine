//! Electrify: the move its target uses later this turn becomes an Electric move.
//!
//! Its own `onTryHit` fails it against a target that has already moved this turn, unless
//! that target came in this turn (Showdown's `activeTurns` is still 0), as Helping Hand
//! checks (`moves/helpinghand.rs`). Then it starts a condition on the target as
//! Showdown's `addVolatile` does: it fails if the target has it already, and effects that
//! keep conditions off are asked (`status_guards.rs`). It says
//! `-singleturn|p2a: Garchomp|move: Electrify`, and lasts to the end of the turn, ending
//! silently.
//!
//! The condition's `onModifyType`, at priority -2 (`modify_type.rs`), makes each move its
//! holder uses Electric, except Struggle. It runs after the abilities that turn Normal
//! moves into another type, so a move they changed becomes Electric anyway, still marked
//! as changed by them, as Showdown's `typeChangerBoosted` stays. Everything that reads
//! the move's type reads Electric: a Ground type is immune, saying
//! `-immune|p2a: Garchomp`, and abilities that absorb or draw Electric moves act.
//!
//! It also holds the state struct [`Electrify`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use super::{MoveHooks, OwnTryHit, struggle};
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::modify_type::ModifyType;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, LineKind, MoveId, TypeName, Visibility};

/// Its id, as the move's and the condition's.
pub(crate) const ID: &str = "electrify";

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Electrify is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    // Showdown's `!willMove(target) && target.activeTurns` fails it.
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        battle.will_move(target) || battle.state.pokemon(target).active_turns() == 0
    })),
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 || pokemon.volatiles().get::<Electrify>().is_some() {
            return Ok(false);
        }
        match battle.volatile_refused(target, ID, user, effect())? {
            Some(Refusal::Loud) => return Ok(false),
            Some(Refusal::Quiet) => return Ok(true),
            None => {}
        }
        battle.start_volatile(target, Volatile::Electrify(Electrify {}), Some(1));
        let args = vec![battle.pokemon_arg(target), Arg::KindedEffect(effect())];
        battle.add(LineKind::SingleTurn, args);
        Ok(true)
    },
};

/// What the condition does beyond changing moves' type: it lasts the turn, and ends
/// silently.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does to its holder's moves.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: -2,
        run: |_, _, usable| {
            if !struggle::is(usable.id) {
                usable.kind = Some(TypeName::Electric);
            }
        },
    }),
    ..Hooks::NONE
};

/// Electrify's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Electrify {}
