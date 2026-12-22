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
//! Struggle is never blocked. Showdown sorts the `BeforeMove` handlers of two foes with
//! Imprison by Speed, which can tie, so a battle with both stops instead.

use std::borrow::Cow;

use super::MoveHooks;
use crate::battle::Battle;
use crate::{Arg, Effect, EffectName, LineKind, MoveId, PokemonId, StepError};

/// Showdown's name for the condition, which is the move's.
fn condition() -> EffectName {
    EffectName::new("imprison").expect("Imprison is an effect")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let volatiles = battle.state.pokemon_mut(user).volatiles_mut();
        if volatiles.contains_key(&condition()) {
            return Ok(false);
        }
        volatiles.insert(condition(), None);
        let imprison = MoveId::new("imprison").expect("Imprison is a move");
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Effect(Effect::Move(imprison)),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(true)
    },
};

/// The moves a Pokémon's foes' Imprison blocks for it, or `None` if no foe on the field
/// has used Imprison.
pub(crate) fn blocked(battle: &Battle<'_>, pokemon: PokemonId) -> Option<Vec<MoveId>> {
    let holders: Vec<PokemonId> = battle
        .foes(pokemon)
        .into_iter()
        .filter(|foe| {
            battle
                .state
                .pokemon(*foe)
                .volatiles()
                .contains_key(&condition())
        })
        .collect();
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
///
/// # Errors
///
/// If more than one foe has used Imprison.
pub(crate) fn stops_move(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Result<bool, StepError> {
    let holders = battle
        .foes(user)
        .into_iter()
        .filter(|foe| {
            battle
                .state
                .pokemon(*foe)
                .volatiles()
                .contains_key(&condition())
        })
        .count();
    if holders > 1 {
        return Err(StepError::Unported(Cow::Borrowed(
            "Imprison used by two foes",
        )));
    }
    let blocked = blocked(battle, user).is_some_and(|moves| moves.contains(&id));
    if !blocked || id.as_str() == "struggle" {
        return Ok(false);
    }
    let imprison = MoveId::new("imprison").expect("Imprison is a move");
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(Effect::Move(imprison)),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    Ok(true)
}
