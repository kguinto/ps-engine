//! Ingrain: its user puts down roots. It heals by a sixteenth of its maximum HP at the
//! end of each turn, can't switch out, can't be forced out, and is on the ground.
//!
//! Using it starts a condition on the user, `-start|p1a: Venusaur|move: Ingrain`, and
//! fails if it's already there. The condition:
//!
//! - heals at the end of the turn, in step 7, by its holder's recorded speed
//!   (`end_of_turn.rs`), with `[from] Ingrain`;
//! - traps its holder openly as each turn starts, unless it's a Ghost type, which can't
//!   be trapped (`trapping.rs`), as Showdown's `onTrapPokemon`;
//! - stops a move such as Roar forcing it out, saying `-activate|p1a: Venusaur|move:
//!   Ingrain`, without the move failing (`drag.rs`). Suction Cups and Guard Dog are asked
//!   first, at a higher priority;
//! - puts its holder on the ground, so Ground moves hit a Flying type
//!   (`grounded.rs`).
//!
//! Baton Pass passes it on (`moves/batonpass.rs`).

use super::MoveHooks;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::conditions::{ConditionHooks, ConditionResidual, Ingrain, Volatile};
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

fn id() -> MoveId {
    MoveId::new("ingrain").expect("Ingrain is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if has(battle, user) {
            return Ok(false);
        }
        battle.start_volatile(user, Volatile::Ingrain(Ingrain {}), None);
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Effect(Effect::Move(id())),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(true)
    },
};

/// What the condition does: it lasts while its holder is on the field, heals at the end
/// of the turn, and stops its holder being forced out.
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
                battle.heal(holder, hp_share(max, 1, 16), cause);
            }
            Ok(())
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    drag_out: Some(|battle, holder| {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(Effect::Move(id())),
        ];
        battle.add(LineKind::Activate, args);
        false
    }),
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
