//! Torment: its target can't use the same move twice in a row.
//!
//! Using it starts a condition on the target, `-start|p1a: Snorlax|Torment`, and fails if
//! it's already there. Effects that keep conditions off, such as Aroma Veil, are asked
//! first (`status_guards.rs`). It lasts while its holder is on the field, and Baton Pass
//! leaves it behind (Showdown's `noCopy`).
//!
//! As each turn starts, its holder's last move is disabled, unless that was Struggle:
//! Showdown's `onDisableMove`, in the `DisableMove` event (`disable_move.rs`). With
//! nothing left, its holder Struggles (`moves/struggle.rs`). It has no `onBeforeMove`,
//! so a move chosen before it started is used even if it was the last one.
//!
//! It also holds the state struct [`Torment`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};
use serde::{Deserialize, Serialize};

fn id() -> MoveId {
    MoveId::new("torment").expect("Torment is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        // Showdown's `addVolatile` fails on a Pokémon that has it already.
        if pokemon.hp() == 0 || has(battle, target) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) =
            battle.volatile_refused(target, "torment", user, Effect::Move(id()))?
        {
            return Ok(refusal.into());
        }
        battle.start_volatile(target, Volatile::Torment(Torment {}), None);
        battle.add_start(target, Arg::MoveCondition(id()));
        Ok(HitOutcome::Did)
    },
};

/// What the condition does at the moments the event runner runs: it disables its
/// holder's last move as the turn starts, unless that was Struggle.
pub(crate) const EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        if let Some(last) = battle.state.pokemon(pokemon).last_move()
            && !super::struggle::is(last)
        {
            disabled.disable(last);
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond disabling moves: it lasts while its holder is on the
/// field, unless something such as Mental Herb ends it, and says
/// `-end|p1a: Snorlax|Torment` then.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::MoveCondition(id())];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: true,
    visibility: Visibility::Log,
};

fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Torment>()
        .is_some()
}

/// Torment's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Torment {}
