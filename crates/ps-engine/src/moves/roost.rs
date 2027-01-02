//! Roost: its user heals half its maximum HP and stops being a Flying type for the rest
//! of the turn.
//!
//! The healing is its data's (`heal`, `status_move.rs`). If its user has all its HP the
//! move fails there, `-fail|p1a: Corviknight|heal`, and nothing more happens. Otherwise
//! its data's `self` effect starts a condition on its user (`roost`), which says
//! `-singleturn|p1a: Corviknight|move: Roost`. Showdown starts it in `selfDrops`, after
//! the `Hit` event; the move's hooks start it just before, which comes to the same, as
//! no effect in Champions reacts to a Pokémon's own Roost hitting it. Showdown's
//! `onStart` turns it down for a Terastallized Pokémon, which Champions doesn't have.
//! The condition lasts the turn, and ends silently in step 25 of the end of the turn, by
//! its holder's recorded speed (`end_of_turn.rs`).
//!
//! While it's there, Showdown's `onType` takes Flying out of its holder's types
//! ([`without_flying`]), which every check of a type reads (`Pokemon::types`): Ground
//! moves hit it, as it's on the ground (`grounded.rs`), Electric moves are no longer
//! super effective for its being a Flying type, and its Flying moves lose their
//! same-type bonus. A pure Flying type becomes Normal, as Showdown's `getTypes` makes a
//! Pokémon with no types left. A Fire and Flying type that Burn Up left as `???` and
//! Flying is left with only `???`, which counts as no type at all, so it isn't Normal
//! (`pokemon_types.rs`). A type an effect added, as Forest's Curse adds Grass, stays.
//!
//! Showdown keeps the types from before (`typeWas`) for Transform (`transform.rs`);
//! they're the types without the condition, so nothing is kept here.
//!
//! It also holds the state struct [`Roost`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::moves::HitOutcome;
use crate::pokemon_types::PokemonType;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, TypeName};
use serde::{Deserialize, Serialize};

fn effect() -> Effect {
    Effect::Move(MoveId::new("roost").expect("Roost is a move"))
}

/// What its data's `self` effect does, once its data's healing has worked
/// (`status_move.rs`).
pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        start(battle, user);
        Ok(HitOutcome::Nothing)
    },
};

/// What the condition does beyond taking Flying away: it lasts the turn, and ends
/// silently in step 25 of the end of the turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(25),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Starts the condition on Roost's user, as its data's `self` effect asks once it has
/// healed: Showdown's `addVolatile('roost')`. A Pokémon can't have it already, as it
/// lasts only the turn the move is used.
fn start(battle: &mut Battle<'_>, user: PokemonId) {
    let pokemon = battle.state.pokemon(user);
    if pokemon.hp() == 0 || pokemon.volatiles().get::<Roost>().is_some() {
        return;
    }
    battle.start_volatile(user, Volatile::Roost(Roost {}), Some(1));
    let args = vec![battle.pokemon_arg(user), Arg::KindedEffect(effect())];
    battle.add(LineKind::SingleTurn, args);
}

/// The condition's `onType`: a Pokémon's types, as Showdown lists them before it adds
/// any type an effect added, without Flying. Showdown's `getTypes` then makes a Pokémon
/// with none left Normal (`pokemon_types.rs`).
pub(crate) fn without_flying(types: Vec<PokemonType>) -> Vec<PokemonType> {
    types
        .into_iter()
        .filter(|&kind| kind != PokemonType::Typed(TypeName::Flying))
        .collect()
}

/// Roost's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Roost {}

#[cfg(test)]
mod tests {
    use crate::TypeName;
    use crate::pokemon_types::{PokemonType, TypeChange};

    #[test]
    fn flying_goes_and_nothing_left_is_normal() {
        let typed = PokemonType::Typed;
        let none = TypeChange::default();
        assert_eq!(
            none.listed_for(&[TypeName::Flying], true, true),
            [typed(TypeName::Normal)]
        );
        assert_eq!(
            *none.types_for(&[TypeName::Steel, TypeName::Flying], true),
            [TypeName::Steel]
        );
        let burnt_up = TypeChange {
            set: Some(vec![PokemonType::Typeless, typed(TypeName::Flying)]),
            added: Some(TypeName::Grass),
            ..TypeChange::default()
        };
        assert_eq!(
            burnt_up.listed_for(&[TypeName::Fire, TypeName::Flying], true, true),
            [PokemonType::Typeless, typed(TypeName::Grass)]
        );
        assert_eq!(*burnt_up.types_for(&[], true), [TypeName::Grass]);
    }
}
