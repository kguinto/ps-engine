//! Magnet Rise: its user floats for 5 turns, this one included, so Ground moves don't
//! affect it.
//!
//! Before it's used, its check (Showdown's `onTry`, which comes with `PrepareHit`) fails
//! it if the user has used Ingrain, with `-fail` and `[still]` (`use_move.rs`). Smack
//! Down's condition fails it too, and Gravity cancels it there; neither is ported. Then
//! it starts a condition on its user, `-start|p1a: Metagross|Magnet Rise`, and fails if
//! it's already there. The condition keeps its holder off the ground (`grounded.rs`):
//! a Ground move doesn't affect it, saying `-immune|p1a: Metagross`. It counts down in
//! step 18 of the end of the turn, by its holder's recorded speed (`end_of_turn.rs`),
//! and says `-end|p1a: Metagross|Magnet Rise` when it runs out.
//!
//! Its `onImmunity` gives an immunity to `Ground` that only Showdown's
//! `runStatusImmunity` asks about, which nothing asks with `Ground`. Baton Pass passes
//! the condition on, as Showdown has no `noCopy` for it.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, MagnetRise, Volatile};
use crate::moves::ingrain;
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError};

/// How many turns it lasts.
const TURNS: u8 = 5;

fn effect() -> Effect {
    Effect::Move(MoveId::new("magnetrise").expect("Magnet Rise is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        if has(battle, user) {
            return Ok(false);
        }
        battle.start_volatile(user, Volatile::MagnetRise(MagnetRise {}), Some(TURNS));
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Effect(effect()),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(true)
    },
};

/// Its check before it's used, Showdown's `onTry`: it fails if its user has used
/// Ingrain.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it's a `PrepareHit`, whose other checks can stop the battle"
)]
pub(crate) fn can_go_ahead(
    battle: &mut Battle<'_>,
    user: PokemonId,
    _: MoveId,
    _: u8,
) -> Result<bool, StepError> {
    Ok(!ingrain::has(battle, user))
}

/// What the condition does beyond keeping its holder off the ground: it lasts 5 turns,
/// counted down in step 18 of the end of the turn, and says so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(18),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: Some(|battle, holding, effect| {
        if let Holding::Pokemon(holder) = holding {
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(effect),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: false,
    drag_out: None,
};

/// Whether a Pokémon is floating by Magnet Rise.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<MagnetRise>()
        .is_some()
}
