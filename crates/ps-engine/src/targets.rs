//! Who a move is aimed at, and who it hits: Showdown's `getTarget`, `getRandomTarget` and
//! `getMoveTargets` in Champions.
//!
//! A move aimed at one Pokémon hits the one chosen, or its user. A spread move hits
//! everyone next to its user that it can, its user's partner first for moves that hit
//! allies too, then the foes from the left. Showdown still picks one foe at random for
//! the `move` line to name, which is the roll `t1:p1a:rockslide:shown-target`; it
//! changes nothing else. With no foe left, the line names the foe on the left, and then,
//! if the move hits anyone, the last it hits instead.
//!
//! When a chosen foe has fainted, Showdown picks another foe at random, the roll
//! `t1:p1b:bodyslam:target`. With none left, the move is aimed at the foe on the left and
//! fails for want of a target. A move aimed at a partner that has fainted isn't aimed
//! again: it fails too, unless it could have been aimed at its user, which it then is.
//! A failing move's `move` line still names whom it was aimed at, as Showdown's does.
//!
//! In singles a move aimed at one Pokémon can be chosen without a target. Showdown's
//! `getRandomTarget` then aims it at the user if it can be, at nobody if it's aimed only
//! at an ally, and otherwise at the foe.
//!
//! Champions' `commanding` volatile also steers targets in Showdown, but nothing ported
//! starts it.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::moves;
use crate::{
    EffectMoment, GameType, Moment, MoveId, MoveTarget, Pick, PokemonId, Position, Question,
    RollId, RollValue, Slot, StepError,
};

/// Who a move is aimed at.
pub(crate) struct Aim {
    /// Whom the `move` line names, or `None` for nobody, which Showdown writes `null`.
    pub shown: Option<PokemonId>,
    /// Whom it tries to hit, in order. With nobody, the move fails.
    pub targets: Vec<PokemonId>,
}

impl Aim {
    /// Aimed at one Pokémon, which it tries to hit.
    fn at(target: PokemonId) -> Self {
        Self {
            shown: Some(target),
            targets: vec![target],
        }
    }

    /// Named on the `move` line, if anyone, but with nobody to hit.
    const fn nobody(shown: Option<PokemonId>) -> Self {
        Self {
            shown,
            targets: Vec::new(),
        }
    }
}

/// Whether a move aimed this way hits everyone next to its user.
pub(crate) const fn spread(kind: MoveTarget) -> bool {
    matches!(kind, MoveTarget::AllAdjacent | MoveTarget::AllAdjacentFoes)
}

/// Who a move is aimed at. `occurrence` is which use of the move this will be this
/// turn, for the names of its rolls.
///
/// # Errors
///
/// If a roll can't be made, or the move is chosen without a target in doubles.
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    occurrence: u8,
) -> Result<Aim, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let kind = moves::target_type(battle.patch, battle.state.pokemon(user), id);
    // Moves aimed at the user, its side or the whole field show the user as their target.
    if matches!(
        kind,
        MoveTarget::Self_ | MoveTarget::AllySide | MoveTarget::All
    ) {
        return Ok(Aim::at(user));
    }
    let roll = |battle: &Battle<'_>, question| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: crate::Effect::Move(id).name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question,
    };
    if spread(kind) {
        let foes = battle.foes(user);
        let name = roll(battle, Question::ShownTarget);
        let shown = match pick(battle, name, &foes)? {
            Some(foe) => foe,
            None => on_the_left(battle, user)?,
        };
        let mut targets: Vec<PokemonId> = Vec::new();
        if kind == MoveTarget::AllAdjacent {
            targets.extend(
                battle
                    .state
                    .active()
                    .into_iter()
                    .map(|(_, id)| id)
                    .filter(|&id| {
                        id.side == user.side && id != user && battle.state.pokemon(id).hp() > 0
                    }),
            );
        }
        targets.extend(foes);
        // Showdown names the last it hits instead of a foe it can't.
        let shown = match targets.last() {
            Some(&last) if !targets.contains(&shown) => last,
            _ => shown,
        };
        return Ok(Aim {
            shown: Some(shown),
            targets,
        });
    }
    let name = roll(battle, Question::Target);
    let aimed = match chosen {
        Some(at) if moves::valid_target(kind, position, at) => battle.state.at(at),
        Some(_) => None,
        // In doubles, Showdown aims a move without a target at random when it's chosen,
        // before the turn's order is known.
        None if battle.state.game_type() == GameType::Doubles => {
            return Err(StepError::Unported(Cow::Borrowed("a move aimed at random")));
        }
        None => return random_target(battle, user, kind, name).map(|target| land(battle, target)),
    };
    let target = match aimed {
        Some(target) if !battle.fainted(target) => Some(target),
        // A partner that has fainted stays the target, so the move fails.
        Some(target) if target.side == user.side => {
            return Ok(if kind == MoveTarget::AdjacentAllyOrSelf {
                Aim::at(user)
            } else {
                Aim::nobody(Some(target))
            });
        }
        _ => random_target(battle, user, kind, name)?,
    };
    Ok(land(battle, target))
}

/// Who a move aimed at one Pokémon hits: nobody if it's aimed at nobody, or at a
/// Pokémon that has fainted, as Showdown's `getMoveTargets`.
fn land(battle: &Battle<'_>, target: Option<PokemonId>) -> Aim {
    match target {
        Some(target) if !battle.fainted(target) => Aim::at(target),
        shown => Aim::nobody(shown),
    }
}

/// Whom Showdown's `getRandomTarget` aims a move at when its chosen target can't be:
/// its user, if the move can be aimed at it; a partner, at random, if it's aimed only at
/// one; otherwise a foe that hasn't fainted, at random, or the foe on the left if none
/// is left.
fn random_target(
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
                    id.side == user.side && id != user && battle.state.pokemon(id).hp() > 0
                })
                .collect();
            pick(battle, name, &partners)
        }
        _ if singles => on_the_left(battle, user).map(Some),
        _ => {
            let foes = battle.foes(user);
            match pick(battle, name, &foes)? {
                Some(foe) => Ok(Some(foe)),
                None => on_the_left(battle, user).map(Some),
            }
        }
    }
}

/// One of some Pokémon on the field, at random as Showdown's `sample`, or `None` if
/// there are none, which takes no roll.
fn pick(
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
/// If there's nobody there, which Showdown never has once a battle has started.
fn on_the_left(battle: &Battle<'_>, user: PokemonId) -> Result<PokemonId, StepError> {
    battle
        .state
        .at(Position::new(user.side.foe(), Slot::A))
        .ok_or(StepError::Unported(Cow::Borrowed(
            "a move aimed at an empty position",
        )))
}
