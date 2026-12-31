//! Eerie Spell: an attack that takes 3 PP from the last move its target used.
//!
//! Its side effect, certain to come up but still rolled (`t1:p1a:eeriespell:p2a:effect`,
//! `side_effects.rs`), takes the PP as Spite does (`moves/spite.rs`), and says so:
//! `-activate|p2a: Snorlax|move: Eerie Spell|Body Slam|3`. It takes only what's left, if
//! that's less, and says nothing if it takes none: the target has fainted, hasn't used a
//! move since it came in, no longer has the move it used, as after Struggle, or the move
//! has no PP left. Taking PP counts as the move having been used, which matters to Last
//! Resort. It's a sound move, so it hits through a substitute, and its side effect acts
//! there too.

use super::AttackHooks;
use super::spite::{add_taken, deduct_pp};
use crate::MoveId;

/// How much PP it takes.
const TAKES: u8 = 3;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        let target = hit.target;
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 {
            return Ok(());
        }
        let Some(last) = pokemon.last_move() else {
            return Ok(());
        };
        let taken = deduct_pp(battle, target, last, TAKES);
        if taken > 0 {
            let eerie_spell = MoveId::new("eeriespell").expect("Eerie Spell is a move");
            add_taken(battle, target, eerie_spell, last, taken);
        }
        Ok(())
    }),
    ..AttackHooks::NONE
};
