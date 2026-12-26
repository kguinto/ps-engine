//! Who a spread move is aimed at: everyone next to its user that it can hit, its user's
//! partner first for a move that hits allies too, as Misty Explosion does, then the foes
//! from the left. Showdown still picks one foe at random for the `move` line to name,
//! which is the roll `t1:p1a:rockslide:shown-target`; it changes nothing else. With no
//! foe left, the line names the foe on the left, and then, if the move hits anyone, the
//! last it hits instead. In singles the line names the foe without a roll. Champions
//! leaves a Pokémon inside its partner's mouth through Commander out of all of this
//! (`conditions/commanding.rs`).
//!
//! A move aimed at one Pokémon that its own `onModifyMove` makes a spread move, as
//! Expanding Force's does on Psychic Terrain, is aimed again as a spread move once that
//! has run, as Showdown's `useMoveInner` picks the foe its line names afresh then
//! ([`aim_again`]), under the same roll name.
//!
//! The rest of aiming is in `targets.rs`.

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::targets::{Aim, on_the_left, pick, reachable_foes};
use crate::{
    EffectMoment, GameType, Moment, MoveId, MoveTarget, PokemonId, Question, RollId, StepError,
};

/// Who a move aimed this way, at everyone next to its user, is aimed at again, once its
/// own `onModifyMove` has made it a spread move, as Expanding Force's does on Psychic
/// Terrain: Showdown's `useMoveInner` then picks the foe its `move` line names afresh,
/// by the roll `t1:p1a:expandingforce:shown-target`. `occurrence` is which use of the
/// move this is in the turn.
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn aim_again(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
    occurrence: u8,
) -> Result<Aim, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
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
    spread_aim(battle, user, kind, name)
}

/// Who a spread move is aimed at: everyone next to its user that it can hit, its user's
/// partner first for a move that hits allies too, then the foes from the left, with the
/// foe its `move` line names picked by the roll `name`.
pub(crate) fn spread_aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
    name: RollId,
) -> Result<Aim, StepError> {
    let shown = shown_foe(battle, user, name)?;
    Ok(aim_naming(battle, user, kind, shown))
}

/// Who a spread move is aimed at, as [`spread_aim`], with its `move` line naming `shown`
/// rather than a foe picked at random, as Showdown's `useMove` does with the target it's
/// given, as Magic Bounce gives the user of the move it sends back (`bounced_move.rs`):
/// unless the move can't hit `shown`, when the line names the last it hits.
pub(crate) fn aim_naming(
    battle: &Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
    shown: PokemonId,
) -> Aim {
    let foes = reachable_foes(battle, user);
    let mut targets: Vec<PokemonId> = Vec::new();
    if kind == MoveTarget::AllAdjacent {
        targets.extend(
            battle
                .state
                .active()
                .into_iter()
                .map(|(_, id)| id)
                .filter(|&id| {
                    id.side == user.side
                        && id != user
                        && battle.state.pokemon(id).hp() > 0
                        && !commanding::is_commanding(battle, id)
                }),
        );
    }
    targets.extend(foes);
    // Showdown names the last it hits instead of a foe it can't.
    let shown = match targets.last() {
        Some(&last) if !targets.contains(&shown) => last,
        _ => shown,
    };
    Aim {
        shown: Some(shown),
        targets,
        drawn_by: None,
        smart: false,
        undrawn: None,
    }
}

/// The foe a spread move's `move` line names: one that hasn't fainted, picked at random
/// by the roll `name`, or the foe on the left if none is left. In singles, Showdown
/// names the foe without a roll.
pub(crate) fn shown_foe(
    battle: &mut Battle<'_>,
    user: PokemonId,
    name: RollId,
) -> Result<PokemonId, StepError> {
    let picked = if battle.state.game_type() == GameType::Singles {
        None
    } else {
        let foes = reachable_foes(battle, user);
        pick(battle, name, &foes)?
    };
    match picked {
        Some(foe) => Ok(foe),
        None => on_the_left(battle, user),
    }
}
