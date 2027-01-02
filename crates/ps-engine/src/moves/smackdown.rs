//! Smack Down: an attack that brings its target down to the ground for as long as it
//! stays on the field.
//!
//! Its data asks for a condition on each target it hits (`smackdown`), which starts once
//! the damage is dealt, before the target's effects react to the hit (`one_hit.rs`), so
//! an Air Balloon pops after it. It doesn't start on a target that has fainted. As it
//! starts (Showdown's `onStart`) it works out whether there's anything to bring down: a
//! Flying type, or a Pokémon with Levitate or Eelevate, unless an Iron Ball, Ingrain or
//! Gravity holds it down already. The ability counts even against a Mold Breaker user,
//! since Showdown asks `hasAbility`, which a move's Mold Breaker doesn't stop
//! ([`Battle::ability_works`]). A Pokémon in the air from Fly or Bounce is brought
//! down whatever holds it, and its move this turn is canceled if it hasn't struck yet
//! (`two_turn.rs`). So is one held up by Magnet Rise, whose condition is deleted with no
//! `-end`. If there's nothing to bring down, the condition doesn't start and nothing is
//! said, though its state still takes a number (`numbering.rs`). So a Pokémon holding
//! an Air Balloon but not a Flying type isn't marked, though the hit pops its balloon,
//! which leaves it on the ground all the same. Otherwise it says
//! `-start|p2a: Corviknight|Smack Down`. Showdown also ends Telekinesis, which isn't in
//! Champions.
//!
//! Started again while it's there (`onRestart`), it brings its holder down from Fly or
//! Bounce in the same way, saying `-start` again, and otherwise does nothing.
//!
//! While it's there its holder is on the ground (`grounded.rs`), so Ground moves hit it
//! and terrains affect it, an Iron Ball no longer makes a Ground move neutral against it
//! (`effects/items/ironball.rs`), and Magnet Rise fails (`moves/magnetrise.rs`). It has
//! no end of its own: it goes when its holder leaves the field. Baton Pass doesn't pass
//! it on (`noCopy`).
//!
//! Smack Down can hit a Pokémon in the air from Fly or Bounce (`semi_invulnerable.rs`).
//!
//! It also holds the state struct [`SmackDown`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::AttackHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::moves::{gravity, ingrain, magnetrise};
use crate::{Arg, Effect, MoveId, PokemonId, StepError, TypeName, two_turn};
use serde::{Deserialize, Serialize};

/// Showdown's id for the condition.
const ID: &str = "smackdown";

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Smack Down is a move"))
}

pub(super) const HOOKS: AttackHooks = AttackHooks {
    hit: Some(start),
    ..AttackHooks::NONE
};

/// The condition's own handlers: it has no end and no count, and Baton Pass leaves it
/// behind.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// Starts the condition on a target the attack hit, or starts it again: Showdown's
/// `addVolatile('smackdown')`.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn start(battle: &mut Battle<'_>, _: PokemonId, target: PokemonId) -> Result<(), StepError> {
    if battle.state.pokemon(target).hp() == 0 {
        return Ok(());
    }
    if has(battle, target) {
        // Showdown's `onRestart`.
        if two_turn::bring_down(battle, target) {
            battle.add_start(target, Arg::BareEffect(effect()));
        }
        return Ok(());
    }
    let pokemon = battle.state.pokemon(target);
    let mut applies = (pokemon.types().contains(&TypeName::Flying)
        || battle.ability_works(target, "levitate")
        || battle.ability_works(target, "eelevate"))
        && !(battle.has_item(target, "ironball")
            || ingrain::has(battle, target)
            || gravity::on(battle));
    if two_turn::bring_down(battle, target) {
        applies = true;
    }
    if magnetrise::has(battle, target) {
        battle.remove_condition(At::Volatile(target, "magnetrise"));
        applies = true;
    }
    if !applies {
        // Showdown numbers the condition's state before `onStart` turns it down, and
        // doesn't give the number back (`numbering.rs`).
        battle.take_start_order(true);
        return Ok(());
    }
    battle.start_volatile(target, Volatile::SmackDown(SmackDown {}), None);
    battle.add_start(target, Arg::BareEffect(effect()));
    Ok(())
}

/// Whether a Pokémon has been brought down by Smack Down.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<SmackDown>()
        .is_some()
}

/// Smack Down's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SmackDown {}
