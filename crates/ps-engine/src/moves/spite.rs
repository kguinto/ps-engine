//! Spite: takes up to 4 PP from the last move its target used.
//!
//! It fails if the target hasn't used a move since it came in, if it no longer has that
//! move, or if the move has no PP left. Taking PP counts as the move having been used,
//! as in Showdown, which matters to Last Resort. Eerie Spell takes PP the same way
//! (`moves/eeriespell.rs`), through [`deduct_pp`].

use super::MoveHooks;
use crate::battle::Battle;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

/// How much PP it takes.
const TAKES: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let Some(last) = battle.state.pokemon(target).last_move() else {
            return Ok(HitOutcome::Failed);
        };
        let taken = deduct_pp(battle, target, last, TAKES);
        if taken == 0 {
            return Ok(HitOutcome::Failed);
        }
        let spite = MoveId::new("spite").expect("Spite is a move");
        add_taken(battle, target, spite, last, taken);
        Ok(HitOutcome::Did)
    },
};

/// Takes up to `amount` PP from one of a Pokémon's moves, as Showdown's `deductPP`, and
/// gives how much it took: none if it doesn't have the move, as after Struggle, or the
/// move has none left. Unless it doesn't have the move, it counts as used.
pub(super) fn deduct_pp(battle: &mut Battle<'_>, target: PokemonId, id: MoveId, amount: u8) -> u8 {
    let Some(pp) = battle
        .state
        .pokemon(target)
        .moves()
        .iter()
        .find(|slot| slot.id == id)
        .map(|slot| slot.pp)
    else {
        return 0;
    };
    battle.write_move_used(target, id, true);
    let taken = pp.min(amount);
    if taken > 0 {
        battle.set_pp(target, id, pp - taken);
    }
    taken
}

/// Says PP was taken: `-activate|p2a: Snorlax|move: Spite|Body Slam|4`.
pub(super) fn add_taken(
    battle: &mut Battle<'_>,
    target: PokemonId,
    by: MoveId,
    from: MoveId,
    taken: u8,
) {
    let args = vec![
        battle.pokemon_arg(target),
        Arg::Effect(Effect::Move(by)),
        Arg::Effect(Effect::Move(from)),
        Arg::Number(i32::from(taken)),
    ];
    battle.add(LineKind::Activate, args);
}
