//! Sparkling Aria: once it's done, it cures the burn of the Pokémon it hit.
//!
//! Its side effect, certain to come up, though its chance is still rolled
//! (`side_effects.rs`), starts a condition with no code of its own on each target
//! (`sparklingaria`), as Showdown's `addVolatile`: not on one with no HP left, nor one
//! that has it already, nor if an effect that keeps conditions off stops it. So Shield
//! Dust keeps it off, as it does any side effect on its holder; a substitute doesn't,
//! as the move is a sound move and gets past it.
//!
//! Then its own `onAfterMove` (`after_move.rs`) goes through the Pokémon the move
//! reached (Showdown's `hitTargets`, [`Battle::hit_targets`]). For each other than its
//! user that's still on the field, it takes the condition away, and if the Pokémon had
//! it, or the move reached more than one, cures a burn, saying
//! `-curestatus|p2a: Volcarona|brn|[msg]`. So with two targets, Shield Dust doesn't stop
//! the cure. A Pokémon with no HP left keeps nothing and is cured of nothing. If the user
//! has fainted, the move reached nobody, or Sheer Force took its side effect away,
//! nothing is cured, and the condition is taken away silently from everyone on the
//! field. The condition is otherwise left where it is, as on a target whose move-use
//! didn't reach the `onAfterMove`.
//!
//! It also holds the state struct [`SparklingAria`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use crate::after_move::AfterMove;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{self, Hooks};
use crate::{Effect, MoveId, PokemonId, StatusId, StepError, Visibility};

/// Its id, as the move's and the condition's.
pub(crate) const ID: &str = "sparklingaria";

/// What the condition does: nothing of its own, and it never ends by itself.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Internal,
};

/// The move's own `onAfterMove`.
pub(crate) const EVENTS: Hooks = Hooks {
    after_move: Some(AfterMove {
        priority: 0,
        run: |battle, user, usable| {
            let targets = battle.hit_targets.clone();
            let dropped = effects::drops_side_effects(battle, user, usable.data);
            match targets {
                Some(targets) if !battle.fainted(user) && !dropped => cure(battle, user, &targets),
                _ => {
                    let active: Vec<PokemonId> = battle
                        .state
                        .active()
                        .into_iter()
                        .map(|(_, pokemon)| pokemon)
                        .collect();
                    for pokemon in active {
                        battle.remove_condition(At::Volatile(pokemon, ID));
                    }
                }
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// Starts the condition on a target the side effect came up for, as Showdown's
/// `addVolatile`.
///
/// # Errors
///
/// If something that would stop it is unported, or a roll can't be made.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    user: PokemonId,
) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0 || pokemon.volatiles().get::<SparklingAria>().is_some() {
        return Ok(());
    }
    let effect = Effect::Move(MoveId::new(ID).expect("Sparkling Aria is a move"));
    if battle.volatile_refused(target, ID, user, effect)?.is_none() {
        battle.start_volatile(target, Volatile::SparklingAria(SparklingAria {}), None);
    }
    Ok(())
}

/// Cures the burn of each Pokémon the move reached that had the condition, or of each
/// if it reached more than one.
fn cure(battle: &mut Battle<'_>, user: PokemonId, targets: &[PokemonId]) {
    let several = targets.len() > 1;
    for &pokemon in targets {
        if pokemon == user || battle.state.position(pokemon).is_none() {
            continue;
        }
        // Showdown's `removeVolatile` does nothing to a Pokémon with no HP left.
        let had = battle.state.pokemon(pokemon).hp() > 0
            && battle
                .state
                .pokemon(pokemon)
                .volatiles()
                .get::<SparklingAria>()
                .is_some();
        if had {
            battle.remove_condition(At::Volatile(pokemon, ID));
        }
        if (had || several) && battle.state.pokemon(pokemon).status() == Some(StatusId::Brn) {
            battle.cure_status(pokemon);
        }
    }
}

/// Sparkling Aria's condition's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SparklingAria {}
