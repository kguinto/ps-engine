//! Spite: takes up to 4 PP from the last move its target used.
//!
//! It fails if the target hasn't used a move since it came in, if it no longer has that
//! move, or if the move has no PP left. Taking PP counts as the move having been used,
//! as in Showdown, which matters to Last Resort.

use super::MoveHooks;
use crate::{Arg, Effect, LineKind, MoveId};

/// How much PP it takes.
const TAKES: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let pokemon = battle.state.pokemon(target);
        let Some(last) = pokemon.last_move() else {
            return Ok(false);
        };
        let Some(pp) = pokemon
            .moves()
            .iter()
            .find(|slot| slot.id == last)
            .map(|slot| slot.pp)
        else {
            return Ok(false);
        };
        battle.write_move_used(target, last, true);
        let taken = pp.min(TAKES);
        if taken == 0 {
            return Ok(false);
        }
        battle.set_pp(target, last, pp - taken);
        let spite = MoveId::new("spite").expect("Spite is a move");
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Effect(Effect::Move(spite)),
            Arg::Effect(Effect::Move(last)),
            Arg::Number(i32::from(taken)),
        ];
        battle.add(LineKind::Activate, args);
        Ok(true)
    },
};
