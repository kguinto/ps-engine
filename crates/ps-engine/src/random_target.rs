//! Aiming a move at random, as Showdown's `getRandomTarget` does in Champions when the
//! target chosen can't be had, and the random pick among Pokémon on the field that it
//! and others use: the user, if the move can be aimed at it; a partner at random, if it's
//! aimed only at one; otherwise a foe at random, or the foe on the left if none is left.
//! A Pokémon inside its partner's mouth through Commander isn't picked
//! (`conditions/commanding.rs`).
//!
//! The rest of aiming is in `targets.rs`.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::{GameType, MoveTarget, Pick, PokemonId, Position, RollId, RollValue, Slot, StepError};

/// Whom Showdown's `getRandomTarget` aims a move at when its chosen target can't be:
/// its user, if the move can be aimed at it; a partner, at random, if it's aimed only at
/// one; otherwise a foe that hasn't fainted, at random, or the foe on the left if none
/// is left.
pub(crate) fn random_target(
    battle: &mut Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
    name: RollId,
) -> Result<Option<PokemonId>, StepError> {
    let singles = battle.state.game_type() == GameType::Singles;
    match kind {
        MoveTarget::Self_
        | MoveTarget::All
        | MoveTarget::AllySide
        | MoveTarget::AllyTeam
        | MoveTarget::AdjacentAllyOrSelf => Ok(Some(user)),
        MoveTarget::AdjacentAlly if singles => Ok(None),
        MoveTarget::AdjacentAlly => {
            let partners: Vec<PokemonId> = battle
                .state
                .active()
                .into_iter()
                .map(|(_, id)| id)
                .filter(|&id| {
                    id.side == user.side
                        && id != user
                        && battle.state.pokemon(id).hp() > 0
                        && !commanding::is_commanding(battle, id)
                })
                .collect();
            pick(battle, name, &partners)
        }
        _ if singles => on_the_left(battle, user).map(Some),
        _ => {
            let foes = reachable_foes(battle, user);
            match pick(battle, name, &foes)? {
                Some(foe) => Ok(Some(foe)),
                None => on_the_left(battle, user).map(Some),
            }
        }
    }
}

/// The foes of `user` on the field that haven't fainted and aren't inside a partner's
/// mouth through Commander, from the left: those Champions' `getRandomTarget` picks from.
pub(crate) fn reachable_foes(battle: &Battle<'_>, user: PokemonId) -> Vec<PokemonId> {
    let mut foes = battle.foes(user);
    foes.retain(|&foe| !commanding::is_commanding(battle, foe));
    foes
}

/// One of some Pokémon on the field, at random as Showdown's `sample`, or `None` if
/// there are none, which takes no roll.
pub(crate) fn pick(
    battle: &mut Battle<'_>,
    name: RollId,
    among: &[PokemonId],
) -> Result<Option<PokemonId>, StepError> {
    let Some(&first) = among.first() else {
        return Ok(None);
    };
    let at = |id: PokemonId| battle.state.position(id).expect("it's on the field");
    let list: Vec<RollValue> = among
        .iter()
        .map(|&id| RollValue::Pick(Pick::Position(at(id))))
        .collect();
    Ok(Some(match battle.dice.sample(name, &list)? {
        RollValue::Pick(Pick::Position(at)) => battle.state.at(at).unwrap_or(first),
        _ => first,
    }))
}

/// The foe on the left, fainted or not, as Showdown's `foe.active[0]`.
///
/// # Errors
///
/// If there's nobody there, which Showdown never has once a battle has started: a side
/// always brings at least one Pokémon, which fills the left position, and one that
/// faints there keeps it until it's replaced.
pub(crate) fn on_the_left(battle: &Battle<'_>, user: PokemonId) -> Result<PokemonId, StepError> {
    battle
        .state
        .at(Position::new(user.side.foe(), Slot::A))
        .ok_or(StepError::Unported(Cow::Borrowed(
            "a move aimed at an empty position",
        )))
}
