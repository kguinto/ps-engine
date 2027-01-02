//! Magnet Rise: its user floats for 5 turns, this one included, so Ground moves don't
//! affect it.
//!
//! Before it's used, its own check (Showdown's `onTry`, `MoveHooks::try_use`) fails it if
//! the user has used Ingrain or been brought down by Smack Down (`moves/smackdown.rs`),
//! with `-fail` and `[still]` (`move_checks.rs`). Under Gravity it's disabled, and stopped
//! at `BeforeMove` if chosen before (`moves/gravity.rs`), so its own Gravity check, for
//! the Z-move, can't be reached. Gravity starting brings its holder down. Then
//! it starts a condition on its user, `-start|p1a: Metagross|Magnet Rise`, and fails if
//! it's already there. The condition keeps its holder off the ground (`grounded.rs`):
//! a Ground move doesn't affect it, saying `-immune|p1a: Metagross`. It counts down in
//! step 18 of the end of the turn, by its holder's recorded speed (`end_of_turn.rs`),
//! and says `-end|p1a: Metagross|Magnet Rise` when it runs out.
//!
//! Its `onImmunity` gives an immunity to `Ground` that only Showdown's
//! `runStatusImmunity` asks about, which nothing asks with `Ground`. Baton Pass passes
//! the condition on, as Showdown has no `noCopy` for it.
//!
//! It also holds the state struct [`MagnetRise`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::moves::HitOutcome;
use crate::moves::ingrain;
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};
use serde::{Deserialize, Serialize};

/// How many turns it lasts.
const TURNS: u8 = 5;

fn effect() -> Effect {
    Effect::Move(MoveId::new("magnetrise").expect("Magnet Rise is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    // Showdown's `onTry`: it fails loudly if its user has been brought down by Smack Down
    // or has used Ingrain.
    try_use: Some(|battle, user| {
        (super::smackdown::has(battle, user) || ingrain::has(battle, user)).then_some(Refusal::Loud)
    }),
    try_hit: None,
    hit: |battle, user, _| {
        if has(battle, user) {
            return Ok(HitOutcome::Failed);
        }
        battle.start_volatile(user, Volatile::MagnetRise(MagnetRise {}), Some(TURNS));
        battle.add_start(user, Arg::BareEffect(effect()));
        Ok(HitOutcome::Did)
    },
};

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
    end: Some(|battle, bearer, effect| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::BareEffect(effect)];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: false,
    visibility: Visibility::Log,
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

/// Magnet Rise's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MagnetRise {}
