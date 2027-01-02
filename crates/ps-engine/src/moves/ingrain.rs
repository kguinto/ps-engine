//! Ingrain: its user puts down roots. It heals by a sixteenth of its maximum HP at the
//! end of each turn, can't switch out, can't be forced out, and is on the ground.
//!
//! Using it starts a condition on the user, `-start|p1a: Venusaur|move: Ingrain`, and
//! fails if it's already there. The condition:
//!
//! - heals at the end of the turn, in step 7, by its holder's recorded speed
//!   (`end_of_turn.rs`), with `[from] Ingrain`;
//! - traps its holder openly as each turn starts, unless it's a Ghost type, which can't
//!   be trapped: Showdown's `onTrapPokemon`, in the `TrapPokemon` event
//!   (`trap_pokemon.rs`);
//! - stops a move such as Roar forcing it out, saying `-activate|p1a: Venusaur|move:
//!   Ingrain`, without the move failing (`drag.rs`). Suction Cups and Guard Dog are asked
//!   first, at a higher priority;
//! - puts its holder on the ground, so Ground moves hit a Flying type
//!   (`grounded.rs`).
//!
//! Baton Pass passes it on (`moves/batonpass.rs`).
//!
//! It also holds the state struct [`Ingrain`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::drag::DragOut;
use crate::effects::{Hooks, Trap};
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, MoveId, PokemonId};
use serde::{Deserialize, Serialize};

fn id() -> MoveId {
    MoveId::new("ingrain").expect("Ingrain is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if has(battle, user) {
            return Ok(HitOutcome::Failed);
        }
        battle.start_volatile(user, Volatile::Ingrain(Ingrain {}), None);
        battle.add_start(user, Arg::Effect(Effect::Move(id())));
        Ok(HitOutcome::Did)
    },
};

/// What the condition does: it lasts while its holder is on the field, and heals at the
/// end of the turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(7),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                // Showdown heals at least 1 for a share that isn't 0.
                let max = u32::from(battle.state.pokemon(holder).stats().hp);
                let cause = (HealedBy::MoveCondition(id()), holder);
                battle.heal(holder, hp_share(max, 1, 16), cause)?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: as each turn starts,
/// it traps its holder openly, and it stops a move forcing its holder out.
pub(crate) const EVENTS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: 0,
        run: |battle, _, pokemon, traps| traps.try_trap(battle, pokemon, false),
    }),
    drag_out: Some(DragOut {
        priority: 0,
        refuses: false,
        run: |battle, holder| {
            battle.add_activate(holder, Arg::Effect(Effect::Move(id())));
            false
        },
    }),
    ..Hooks::NONE
};

/// Whether a Pokémon has used Ingrain since it came in, or had it passed on.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Ingrain>()
        .is_some()
}

/// Ingrain's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Ingrain {}
