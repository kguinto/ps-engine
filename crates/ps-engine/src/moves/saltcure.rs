//! Salt Cure: an attack that leaves its target cured in salt, hurt at the end of each
//! turn.
//!
//! Its side effect, sure to happen, starts a condition on the target (`saltcure`), as
//! Showdown's `addVolatile` (`side_effects.rs`): not on a Pokémon with no HP left or
//! that has it already, which says nothing, nor where effects that keep conditions off
//! stop it (`status_guards.rs`). It says `-start|p2a: Snorlax|Salt Cure`. Sheer Force
//! and Shield Dust take the side effect away, as any other.
//!
//! At the end of each turn, in step 13 (`end_of_turn.rs`), it takes a sixteenth of its
//! holder's maximum HP, at least 1, or an eighth from a Water or Steel type, as
//! Champions halves Showdown's own: `-damage|p2a: Snorlax|221/235|[from] Salt Cure`.
//! Magic Guard keeps it off, as any damage that isn't from an attack (`hp_loss.rs`). It
//! lasts while its holder is on the field, and Baton Pass leaves it behind (`noCopy`).
//! Showdown's `onEnd` would say `-end|p2a: Snorlax|Salt Cure`, but nothing ends it while
//! its holder stays in, and leaving the field ends a condition without it.
//!
//! It also holds the state struct [`SaltCure`], which the matching variant of
//! [`Volatile`] wraps.

use serde::{Deserialize, Serialize};

use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError, TypeName, Visibility};

/// Its id, which its condition shares.
pub(crate) const ID: &str = "saltcure";

fn id() -> MoveId {
    MoveId::new(ID).expect("Salt Cure is a move")
}

/// Starts the condition on the target of a hit, as the move's side effect does.
///
/// # Errors
///
/// If something that would keep it off returns one.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0 || pokemon.volatiles().get::<SaltCure>().is_some() {
        return Ok(());
    }
    if battle
        .volatile_refused(target, ID, source, Effect::Move(id()))?
        .is_some()
    {
        return Ok(());
    }
    battle.start_volatile(target, Volatile::SaltCure(SaltCure {}), None);
    battle.add_start(target, Arg::BareEffect(Effect::Move(id())));
    Ok(())
}

/// What the condition does at the end of the turn, and as it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(13),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                let pokemon = battle.state.pokemon(holder);
                let types = pokemon.types();
                let share = if types.contains(&TypeName::Water) || types.contains(&TypeName::Steel)
                {
                    8
                } else {
                    16
                };
                let amount = hp_share(pokemon.stats().hp, 1, share);
                battle.damage_by_move_condition(holder, amount, id())?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: Some(|battle, bearer, effect| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::BareEffect(effect)];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: true,
    visibility: Visibility::Log,
};

/// Salt Cure's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SaltCure {}
