//! Instruct: makes its target use its last move again, straight after Instruct.
//!
//! On hitting, its `onHit` fails, `-fail|p1a: Oranguru` and `[still]`, if the target
//! hasn't used a move since it came in, or if its last move can't be repeated: one marked
//! `failinstruct`, as Instruct, Copycat and the moves that lock their user in are, a
//! two-turn move (`charge`), one that needs a turn to recharge, or one with no PP left.
//! Showdown also fails it on a Dynamaxed target, a Z-Move or a Max Move, which Champions
//! doesn't have, and on a target waiting to use Focus Punch (`moves/focuspunch.rs`) or
//! Beak Blast (`moves/beakblast.rs`); also on one waiting to use Shell Trap, which the
//! engine doesn't port, so no battle it plays gets that far with one.
//!
//! Otherwise it says `-singleturn|p1b: Lopunny|move: Instruct|[of] p1a: Oranguru`, and
//! adds an action for the target to use that move, aimed where it was last aimed
//! (`last_move.rs`), at the front of the turn's queue (`prioritized.rs`). The action is
//! made as Showdown's `resolveAction` makes one as choices are made, so it gets its own
//! fraction of priority, which may roll Quick Claw (`move_priority.rs`), and notes the
//! Pokémon it's aimed at now as its original target (`use_move.rs`). It's then used as
//! a chosen move is, from nothing (`use_move.rs`): it counts as a move action, takes PP,
//! and can be stopped before it's used. A target that hadn't moved yet still has its own
//! move to come. Its rolls are named as another use of the move in the turn:
//! `t3:p1b:slash#2:p2a:damage`.

use crate::moves::HitOutcome;
use ps_data::MoveFlag;

use super::MoveHooks;
use crate::move_priority;
use crate::use_move::{Chosen, MoveAction};
use crate::{Arg, Effect, LineKind, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        let Some(last) = pokemon.last_move() else {
            return Ok(HitOutcome::Failed);
        };
        let flags = &battle.patch.moves[last.as_str()].flags;
        let out_of_pp = pokemon
            .moves()
            .iter()
            .any(|slot| slot.id == last && slot.pp == 0);
        if flags.contains(&MoveFlag::Failinstruct)
            || flags.contains(&MoveFlag::Charge)
            || flags.contains(&MoveFlag::Recharge)
            || out_of_pp
            || super::focuspunch::waiting(battle, target)
            || super::beakblast::waiting(battle, target)
        {
            return Ok(HitOutcome::Failed);
        }
        let aimed = pokemon.last_move_target();
        let args = vec![
            battle.pokemon_arg(target),
            Arg::KindedEffect(Effect::Move(MoveId::new("instruct").expect("a move"))),
            Arg::of(battle.pokemon_arg(user)),
        ];
        battle.add(LineKind::SingleTurn, args);
        let fraction = move_priority::fractional(battle, target, Chosen::Move(last))?;
        let mut action = MoveAction {
            user: target,
            id: Chosen::Move(last),
            target: aimed,
            mega: false,
            moved_up: None,
            quashed: false,
            original_target: aimed.and_then(|at| battle.state.at(at)),
            picked_from: None,
            added: true,
        };
        // With no position to aim at again, Showdown's `resolveAction` picks a foe now.
        crate::first_pick::note(battle, &mut action);
        battle.move_up_new(action, fraction);
        Ok(HitOutcome::Did)
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::Battle;
    use crate::{Position, Rolls, SideId, Slot, sample_battle};

    #[test]
    fn the_action_it_adds_notes_who_is_at_its_target() {
        // Side 2's Snorlax last used Body Slam at side 1's Snorlax; side 1's Garchomp
        // instructs it.
        let mut state = sample_battle::holding("leftovers");
        let at = |side, slot| state.at(Position::new(side, slot)).unwrap();
        let (user, target) = (at(SideId::P1, Slot::B), at(SideId::P2, Slot::A));
        let aimed = Position::new(SideId::P1, Slot::A);
        let victim = at(SideId::P1, Slot::A);
        let instructed = state.pokemon_for_test(target);
        instructed.set_last_move(Some(MoveId::new("bodyslam").unwrap()));
        instructed.set_last_move_target(Some(aimed));
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        assert_eq!(
            (HOOKS.hit)(&mut battle, user, target).unwrap(),
            HitOutcome::Did
        );
        let [(action, _)] = battle.queue.as_slice() else {
            panic!("one action added");
        };
        assert_eq!(action.target, Some(aimed));
        assert_eq!(action.original_target, Some(victim));
        assert!(action.added, "resolved only as Instruct adds it");
        // It's saved as added, and loads back the same.
        let json = serde_json::to_string(action).unwrap();
        assert!(json.contains(r#""added":true"#), "{json}");
        let loaded: MoveAction = serde_json::from_str(&json).unwrap();
        assert_eq!(&loaded, action);
    }

    #[test]
    fn a_move_action_saved_before_added_was_noted_is_saved_the_same() {
        // A queued move action as saved before `added` existed: Instruct's, moved up
        // from nothing.
        let old = r#"{"user":{"side":"p2","index":0},"id":{"move":"bodyslam"},"target":"p1a","mega":false,"moved_up":{"by":null},"original_target":{"side":"p1","index":0}}"#;
        let loaded: MoveAction = serde_json::from_str(old).unwrap();
        assert!(!loaded.added);
        assert_eq!(serde_json::to_string(&loaded).unwrap(), old);
    }
}
