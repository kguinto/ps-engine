//! Imprison: while its user is on the field, its foes can't use any move it knows.
//!
//! Using it starts a condition on the user, which fails if it's already there. The
//! condition does two things, both to the user's foes on the field:
//!
//! - As each turn starts (`next_turn.rs`), it disables their moves that the user knows,
//!   out of sight: the last Pokémon on its side's field isn't told which, only that a
//!   move might be disabled (`ask.rs`), until its player picks one (`reveal.rs`).
//!   Showdown's `onFoeDisableMove`.
//! - Before one of them uses such a move anyway, chosen before Imprison was used, it
//!   stops it: `cant|p1a: Snorlax|move: Imprison|Nasty Plot`. No PP is taken. Showdown's
//!   `onFoeBeforeMove`, at priority 4, before paralysis (1).
//!
//! Struggle is never blocked. A user that has fainted blocks nothing, as Showdown's
//! `foes()` leaves it out. With two foes that have used it, a move either knows is
//! blocked. Showdown sorts their `BeforeMove` handlers by Speed, which can tie and roll,
//! but the order can't change anything: whichever blocks the move writes the same line,
//! which doesn't name it, and stops the move. So the engine doesn't roll for it.
//!
//! It also holds the state struct [`Imprison`], which the matching variant of [`Volatile`](crate::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};
use serde::{Deserialize, Serialize};

/// What the condition does beyond blocking moves: it lasts while its user is on the
/// field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
    drag_out: None,
};

fn imprison() -> MoveId {
    MoveId::new("imprison").expect("Imprison is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<Imprison>()
            .is_some()
        {
            return Ok(false);
        }
        battle.start_volatile(user, Volatile::Imprison(Imprison {}), None);
        battle.add_start(user, Arg::Effect(Effect::Move(imprison())));
        Ok(true)
    },
};

/// A Pokémon's foes on the field that have used Imprison.
fn holders(battle: &Battle<'_>, pokemon: PokemonId) -> Vec<PokemonId> {
    battle
        .foes(pokemon)
        .into_iter()
        .filter(|foe| {
            battle
                .state
                .pokemon(*foe)
                .volatiles()
                .get::<Imprison>()
                .is_some()
        })
        .collect()
}

/// The moves a Pokémon's foes' Imprison blocks for it, or `None` if no foe on the field
/// has used Imprison.
pub(crate) fn blocked(battle: &Battle<'_>, pokemon: PokemonId) -> Option<Vec<MoveId>> {
    let holders = holders(battle, pokemon);
    if holders.is_empty() {
        return None;
    }
    Some(
        holders
            .iter()
            .flat_map(|holder| battle.state.pokemon(*holder).moves())
            .map(|slot| slot.id)
            .filter(|id| id.as_str() != "struggle")
            .collect(),
    )
}

/// Stops a move a foe's Imprison blocks, as it's about to be used, and says so.
pub(crate) fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !blocked(battle, user).is_some_and(|moves| moves.contains(&id)) {
        return false;
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(imprison())),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    true
}

/// Imprison's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imprison {}
