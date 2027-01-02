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
        let aim = targets::aim(
            battle,
            user,
            id,
            chosen,
            action.original_target,
            action.added,
            occurrence,
        )?;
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
    use std::collections::BTreeMap;

    use super::*;
    use crate::{Rest, RollId, RollRecord, Rolls, SideId, Slot, sample_battle};

    const LEFT: Position = Position::new(SideId::P2, Slot::A);
    const RIGHT: Position = Position::new(SideId::P2, Slot::B);

    /// Side 1's Snorlax with Body Slam left without a target, and its first pick: the foe
    /// at `first`, if set, or else the likeliest result, the foe on the left. The foes at
    /// `fainting` faint after the choice. Gives the rolls made, the aim, and the position
    /// kept as where it was aimed.
    fn aim_body_slam(
        first: Option<Position>,
        fainting: &[Position],
    ) -> (Vec<RollRecord>, Aim, Option<Position>) {
        let mut state = sample_battle::holding("leftovers");
        let user = state.at(Position::new(SideId::P1, Slot::A)).unwrap();
        let mut action = MoveAction {
            user,
            id: Chosen::Move(MoveId::new("bodyslam").unwrap()),
            target: None,
            mega: false,
            moved_up: None,
            quashed: false,
            original_target: None,
            picked_from: None,
            added: false,
        };
        note(&Battle::new(&state, Rolls::likeliest(), false), &mut action);
        assert!(
            action
                .picked_from
                .is_some_and(|foes| foes.iter().all(Option::is_some))
        );
        for &at in fainting {
            let foe = state.at(at).unwrap();
            state.pokemon_for_test(foe).set_hp(0);
        }
        let mut chosen = BTreeMap::new();
        if let Some(at) = first {
            let name: RollId = "t1:p1a:bodyslam:target".parse().unwrap();
            chosen.insert(name, RollValue::Pick(Pick::Position(at)));
        }
        let rolls = Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        };
        let mut battle = Battle::new(&state, rolls, false);
        let id = MoveId::new("bodyslam").unwrap();
        let (aim, picked) = aim_late(&mut battle, &action, id, None, 1).unwrap();
        (battle.dice.records().to_vec(), aim, picked)
    }

    /// The names of `records`.
    fn names(records: &[RollRecord]) -> Vec<String> {
        records.iter().map(|record| record.id.to_string()).collect()
    }

    /// The positions a roll could have picked.
    fn options(record: &RollRecord) -> Vec<RollValue> {
        record
            .options
            .iter()
            .map(|option| option.value.clone())
            .collect()
    }

    /// A pick of `position`.
    fn at(position: Position) -> RollValue {
        RollValue::Pick(Pick::Position(position))
    }

    #[test]
    fn a_first_pick_still_there_is_the_only_one() {
        let (records, aim, picked) = aim_body_slam(None, &[]);
        assert_eq!(names(&records), ["t1:p1a:bodyslam:target"]);
        assert_eq!(options(&records[0]), [at(LEFT), at(RIGHT)]);
        assert_eq!(picked, Some(LEFT));
        assert_eq!(aim.targets.len(), 1);
    }

    #[test]
    fn a_first_pick_that_fainted_is_picked_again_but_kept_as_where_it_was_aimed() {
        let (records, aim, picked) = aim_body_slam(None, &[LEFT]);
        assert_eq!(
            names(&records),
            ["t1:p1a:bodyslam:target", "t1:p1a:bodyslam:retarget"]
        );
        assert_eq!(options(&records[1]), [at(RIGHT)]);
        assert_eq!(picked, Some(LEFT));
        let state = sample_battle::holding("leftovers");
        assert_eq!(aim.targets, [state.at(RIGHT).unwrap()]);
    }

    #[test]
    fn a_first_pick_on_the_right_that_fainted_is_picked_again_among_the_foes_left() {
        let (records, aim, picked) = aim_body_slam(Some(RIGHT), &[RIGHT]);
        assert_eq!(
            names(&records),
            ["t1:p1a:bodyslam:target", "t1:p1a:bodyslam:retarget"]
        );
        // The first pick is among the foes there as the choice was made, the second
        // among those left, as Showdown's `randomFoe` leaves out a foe that has fainted.
        assert_eq!(options(&records[0]), [at(LEFT), at(RIGHT)]);
        assert_eq!(records[0].value, at(RIGHT));
        assert_eq!(options(&records[1]), [at(LEFT)]);
        assert_eq!(picked, Some(RIGHT));
        let state = sample_battle::holding("leftovers");
        assert_eq!(aim.targets, [state.at(LEFT).unwrap()]);
    }

    #[test]
    fn with_both_foes_fainted_the_move_is_aimed_at_the_left_and_hits_nobody() {
        // Showdown's `getTarget` asks `getRandomTarget` again, whose `randomFoe` finds
        // nobody, so it makes no roll and gives the foe on the left. That one has
        // fainted, so `getMoveTargets` finds nobody again, and the move has no target.
        let (records, aim, picked) = aim_body_slam(Some(RIGHT), &[LEFT, RIGHT]);
        assert_eq!(names(&records), ["t1:p1a:bodyslam:target"]);
        assert_eq!(picked, Some(RIGHT));
        let state = sample_battle::holding("leftovers");
        assert_eq!(aim.shown, Some(state.at(LEFT).unwrap()));
        assert!(aim.targets.is_empty());
    }
}
