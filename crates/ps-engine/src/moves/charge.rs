//! Charge: raises its user's Special Defense, and doubles the power of its next Electric
//! move.
//!
//! The stat change is in its data. Then it starts a condition on its user, saying
//! `-start|p1a: Jolteon|Charge`, and says it again if it's used while the condition is
//! there, as Showdown's `onRestart`, which changes nothing else. The condition doubles
//! its holder's Electric moves at priority 9 in the `BasePower` event
//! (`damage/base_power.rs`). It ends, saying `-end|p1a: Jolteon|Charge|[silent]`, once
//! its holder has used an Electric move other than Charge (Showdown's `onAfterMove`,
//! among the other effects that act after a move, `effects.rs`), or had one stopped
//! before it was used (`onMoveAborted`, `two_turn.rs`). Otherwise it lasts while its
//! holder is on the field.
//!
//! Electromorphosis and Wind Power start it too, and say so differently; neither is
//! ported.
//!
//! It also holds the state struct [`Charge`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{BasePower, Hook, Hooks};
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag, TypeName};
use serde::{Deserialize, Serialize};

/// What the condition does beyond doubling power: it lasts until it's used up.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
    drag_out: None,
};

/// What the condition does to its holder's Electric attacks.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 9,
        run: |_, _, hit, _| Ok((hit.kind() == Some(TypeName::Electric)).then_some(Modifier::DOUBLE)),
    }),
    ..Hooks::NONE
};

/// The move, whose condition is named after it.
pub(crate) fn id() -> MoveId {
    MoveId::new("charge").expect("Charge is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<Charge>()
            .is_none()
        {
            battle.start_volatile(user, Volatile::Charge(Charge {}), None);
        }
        battle.add_start(user, Arg::BareEffect(effect()));
        Ok(true)
    },
};

/// Whether a move uses up Charge: an Electric move other than Charge itself.
fn uses_up(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()].r#type == TypeName::Electric && id.as_str() != "charge"
}

/// The condition's `onAfterMove`, if the move its holder used ends it, to run with the
/// other effects that act after a move.
pub(crate) fn after_move(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Option<(Effect, Hook)> {
    let charged = battle
        .state
        .pokemon(user)
        .volatiles()
        .get::<Charge>()
        .is_some();
    (charged && uses_up(battle, id)).then(|| {
        let hook = Hook {
            priority: 0,
            run: |battle, holder| {
                end(battle, holder);
                Ok(())
            },
        };
        (effect(), hook)
    })
}

/// The condition's `onMoveAborted`: an Electric move stopped before it was used ends it.
/// It can tie with a two-turn move's (`two_turn.rs`).
pub(crate) fn move_aborted(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) {
    let charged = battle
        .state
        .pokemon(user)
        .volatiles()
        .get::<Charge>()
        .is_some();
    if charged && uses_up(battle, id) {
        end(battle, user);
    }
}

/// Ends the condition, if it's there.
fn end(battle: &mut Battle<'_>, holder: PokemonId) {
    if battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<Charge>()
        .is_none()
    {
        return;
    }
    battle.remove_condition(At::Volatile(holder, "charge"));
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::BareEffect(effect()),
        Arg::Tag(Tag::Silent, None),
    ];
    battle.add(LineKind::VolatileEnd, args);
}

/// Charge's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Charge {}
