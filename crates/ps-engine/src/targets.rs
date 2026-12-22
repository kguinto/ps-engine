//! Who a move is aimed at, and who it hits: Showdown's `getTarget` and `getMoveTargets`
//! in Champions.
//!
//! A move aimed at one Pokémon hits the one chosen, or its user. A spread move hits
//! everyone next to its user that it can, its user's partner first for moves that hit
//! allies too, then the foes from the left. Showdown still picks one foe at random for
//! the `move` line to name, which is the roll `t1:p1a:rockslide:shown-target`; it
//! changes nothing else.
//!
//! In singles a move aimed at one Pokémon can be chosen without a target. Showdown's
//! `getRandomTarget` then aims it at the user if it can be, at nobody if it's aimed only
//! at an ally, and otherwise at the foe.
//!
//! When a chosen target has gone, Showdown picks another at random, which isn't ported.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::moves;
use crate::{
    EffectMoment, GameType, Moment, MoveId, MoveTarget, Pick, PokemonId, Position, Question,
    RollId, RollValue, Slot, StepError,
};

/// Who a move is aimed at.
pub(crate) struct Aim {
    /// Whom the `move` line names.
    pub shown: PokemonId,
    /// Whom it tries to hit, in order.
    pub targets: Vec<PokemonId>,
}

/// Whether a move aimed this way hits everyone next to its user.
pub(crate) const fn spread(kind: MoveTarget) -> bool {
    matches!(kind, MoveTarget::AllAdjacent | MoveTarget::AllAdjacentFoes)
}

/// Who a move is aimed at, or `None` if there's nobody it can be: a move aimed only at an
/// ally in singles. `occurrence` is which use of the move this will be this turn, for
/// the name of its roll.
///
/// # Errors
///
/// If a roll can't be made, or a chosen target has gone.
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    occurrence: u8,
) -> Result<Option<Aim>, StepError> {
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
        return Ok(Some(Aim {
            shown: user,
            targets: vec![user],
        }));
    }
    if spread(kind) {
        let foes = battle.foes(user);
        let Some(&first) = foes.first() else {
            return Err(StepError::Unported(Cow::Borrowed(
                "a spread move with no foe left",
            )));
        };
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position,
                effect: crate::Effect::Move(id).name(),
                target: None,
                hit: None,
                stage: None,
            }),
            occurrence,
            question: Question::ShownTarget,
        };
        let at = |id: PokemonId| battle.state.position(id).expect("it's on the field");
        let list: Vec<RollValue> = foes
            .iter()
            .map(|&foe| RollValue::Pick(Pick::Position(at(foe))))
            .collect();
        let shown = match battle.dice.sample(name, &list)? {
            RollValue::Pick(Pick::Position(at)) => battle.state.at(at).unwrap_or(first),
            _ => first,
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
        return Ok(Some(Aim { shown, targets }));
    }
    let at = match chosen {
        Some(at) => Some(at).filter(|at| moves::valid_target(kind, position, *at)),
        // In doubles, Showdown aims a move without a target at random.
        None if battle.state.game_type() == GameType::Doubles => {
            return Err(StepError::Unported(Cow::Borrowed("a move aimed at random")));
        }
        None => match kind {
            MoveTarget::AdjacentAllyOrSelf => Some(position),
            MoveTarget::AdjacentAlly => return Ok(None),
            _ => Some(Position::new(position.side.foe(), Slot::A)),
        },
    };
    let aimed = at
        .and_then(|at| battle.state.at(at))
        .filter(|id| battle.state.pokemon(*id).hp() > 0)
        .ok_or(StepError::Unported(Cow::Borrowed(
            "a move whose target has gone",
        )))?;
    Ok(Some(Aim {
        shown: aimed,
        targets: vec![aimed],
    }))
}
