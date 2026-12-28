//! The foe picked for a move with no target chosen, as the choice is made, and the pick
//! made again if that foe can't be had as the move is used: Showdown's
//! `getRandomTarget` in `resolveAction`, then in `getTarget`.
//!
//! In doubles, only the automatic choice leaves a move aimed at one Pokémon without a
//! target, and a move aimed at random, as Outrage is, never has one. Showdown picks a
//! foe for either as the choice is made, or as Encore or Instruct gives a Pokémon a new
//! action, and keeps that position as the action's target. As the move starts, its
//! `getTarget` aims it there, unless the foe there has fainted, or, for a move that keeps
//! its target, as one used by a Pokémon with Stalwart does, unless the foe picked has
//! left. Then it picks again. Whichever it hits, the move's user keeps the first
//! position as where it was aimed (`last_move.rs`), so a locked move's next turn and a
//! two-turn move's strike go there, to whoever has come in since.
//!
//! The engine aims these moves only once they're sure to be used (`targets::aimed_late`),
//! as the harness names a first pick only for a move that gets that far. So the action
//! notes the foes Showdown could pick from as the choice was made ([`note`]), and the
//! first pick is made among those as the move is aimed, the roll
//! `t1:p1a:bodyslam:target`. If its foe can't be had, the second pick is the roll
//! `t1:p1a:bodyslam:retarget`, among the foes left. When nobody has fainted or left in
//! between, the first pick is the only one, among the same foes as Showdown's.
//!
//! A move aimed at random that doesn't keep its target picks again whatever happened,
//! so its first pick decides only where it was aimed, which nothing reads unless the
//! move keeps its target. The engine doesn't make that pick: it's aimed once, as the
//! move is used (`targets.rs`). A move aimed its own way, as Counter is, is aimed as
//! `scripted_target.rs` says.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::moves;
use crate::random_target::reachable_foes;
use crate::swap_position;
use crate::targets::{self, Aim};
use crate::use_move::{Chosen, MoveAction};
use crate::{
    GameType, MoveId, MoveTarget, Pick, PokemonId, Position, Question, RollValue, StepError,
};

/// A foe a move's target could be picked from as the choice was made, and where it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Candidate {
    /// Where it was.
    pub at: Position,
    /// Who it was.
    pub pokemon: PokemonId,
}

/// The foes a move's target could be picked from as the choice was made, from the left.
pub(crate) type FoesAtChoice = [Option<Candidate>; 2];

/// Notes on `action` the foes its target could be picked from now, if it's a move whose
/// target Showdown picks as the choice is made and the engine picks only once the move
/// is sure to be used.
pub(crate) fn note(battle: &Battle<'_>, action: &mut MoveAction) {
    action.picked_from = foes_for(battle, action);
}

/// The foes `action`'s target could be picked from now, as for [`note`].
pub(crate) fn foes_for(battle: &Battle<'_>, action: &MoveAction) -> Option<FoesAtChoice> {
    let Chosen::Move(id) = action.id else {
        return None;
    };
    let user = action.user;
    battle.state.position(user)?;
    let scripted =
        moves::target_type(battle.patch, battle.state.pokemon(user), id) == MoveTarget::Scripted;
    if action.target.is_some() || scripted || !targets::aimed_late(battle, user, id, None) {
        return None;
    }
    let mut foes = [None; 2];
    for (place, foe) in foes.iter_mut().zip(reachable_foes(battle, user)) {
        *place = Some(Candidate {
            at: battle.state.position(foe)?,
            pokemon: foe,
        });
    }
    Some(foes)
}

/// Who a move aimed once it's sure to be used is aimed at, and the position picked for
/// it as the choice was made, if it was: its first pick among the foes `action` noted,
/// then a second pick if that foe can't be had. Any other move is aimed as
/// `targets::aim` says. `chosen` is the position it's aimed at, if any, and `occurrence`
/// which use of the move this is in the turn.
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn aim_late(
    battle: &mut Battle<'_>,
    action: &MoveAction,
    id: MoveId,
    chosen: Option<Position>,
    occurrence: u8,
) -> Result<(Aim, Option<Position>), StepError> {
    let user = action.user;
    let candidates: Vec<Candidate> = action
        .picked_from
        .filter(|_| chosen.is_none() && battle.state.game_type() == GameType::Doubles)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    let Some(&leftmost) = candidates.first() else {
        let aim = targets::aim(battle, user, id, chosen, action.original_target, occurrence)?;
        return Ok((aim, None));
    };
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let name = targets::roll_name(battle, position, id, occurrence, Question::Target);
    let list: Vec<RollValue> = candidates
        .iter()
        .map(|candidate| RollValue::Pick(Pick::Position(candidate.at)))
        .collect();
    let first = match battle.dice.sample(name, &list)? {
        RollValue::Pick(Pick::Position(at)) => candidates
            .iter()
            .copied()
            .find(|candidate| candidate.at == at)
            .unwrap_or(leftmost),
        _ => leftmost,
    };
    let picked = MoveAction {
        target: Some(first.at),
        original_target: Some(first.pokemon),
        ..*action
    };
    let chosen = swap_position::chosen_target(battle, user, id, &picked);
    let aim = targets::aim_picked(battle, user, id, chosen, first.pokemon, occurrence)?;
    Ok((aim, Some(first.at)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rolls, SideId, Slot, sample_battle};

    /// Side 1's Snorlax with Body Slam left without a target, and its first pick, which
    /// takes the likeliest result, the foe on the left. With `faints`, that foe faints
    /// after the choice.
    fn aim_body_slam(faints: bool) -> (Vec<String>, Vec<PokemonId>, Option<Position>) {
        let mut state = sample_battle::holding("leftovers");
        let user = state.at(Position::new(SideId::P1, Slot::A)).unwrap();
        let left = state.at(Position::new(SideId::P2, Slot::A)).unwrap();
        let mut action = MoveAction {
            user,
            id: Chosen::Move(MoveId::new("bodyslam").unwrap()),
            target: None,
            mega: false,
            moved_up: None,
            quashed: false,
            original_target: None,
            picked_from: None,
        };
        note(&Battle::new(&state, Rolls::likeliest(), false), &mut action);
        assert!(
            action
                .picked_from
                .is_some_and(|foes| foes.iter().all(Option::is_some))
        );
        if faints {
            state.pokemon_for_test(left).set_hp(0);
        }
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let id = MoveId::new("bodyslam").unwrap();
        let (aim, picked) = aim_late(&mut battle, &action, id, None, 1).unwrap();
        let names = battle
            .dice
            .records()
            .iter()
            .map(|record| record.id.to_string())
            .collect();
        (names, aim.targets, picked)
    }

    #[test]
    fn a_first_pick_still_there_is_the_only_one() {
        let (names, targets, picked) = aim_body_slam(false);
        assert_eq!(names, ["t1:p1a:bodyslam:target"]);
        let left = Position::new(SideId::P2, Slot::A);
        assert_eq!(picked, Some(left));
        assert_eq!(targets.len(), 1);
    }

    #[test]
    fn a_first_pick_that_fainted_is_picked_again_but_kept_as_where_it_was_aimed() {
        let (names, targets, picked) = aim_body_slam(true);
        assert_eq!(
            names,
            ["t1:p1a:bodyslam:target", "t1:p1a:bodyslam:retarget"]
        );
        assert_eq!(picked, Some(Position::new(SideId::P2, Slot::A)));
        let state = sample_battle::holding("leftovers");
        let right = state.at(Position::new(SideId::P2, Slot::B)).unwrap();
        assert_eq!(targets, [right]);
    }
}
