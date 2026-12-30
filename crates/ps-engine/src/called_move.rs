//! A move used from inside another, as Sleep Talk uses one of its user's other moves:
//! Showdown's `useMove`, called by a move as it hits.
//!
//! The called move skips what only a chosen move goes through (`use_move.rs`): it isn't
//! counted as an action, nothing can stop it before it's used, it takes no PP, it isn't
//! its user's last move, and it sets no Choice lock (the move that called it set any).
//! It's aimed as a move chosen with no target is, at a foe at random for one aimed at a
//! single Pokémon, the roll `t3:p1a:crunch:target` (`targets.rs`), except that a move
//! aimed its own way, as Comeuppance, is aimed at random only if its own code doesn't
//! aim it (`scripted_target.rs`). Then it goes through
//! the same steps as a chosen move from its `ModifyMove` on (`use_move::use_inner`). Its
//! `move` line ends `[from] move: Sleep Talk`, a foe's Pressure takes PP from the move
//! that called it, Prankster boosts it if it boosted the move that called it, so a
//! Dark-type foe is immune to an attack Copycat calls (`hit_immunity.rs`), and how it
//! went is its user's result for the turn (`move_result.rs`), whatever the move that
//! called it does after.
//!
//! It becomes Showdown's active move, so once the move that called it is done, the
//! `AfterMove` event is about the called move (`after_move.rs`), though its ties are
//! named after the use of the move that called it.
//!
//! Its rolls are named after its user and the called move, counting each use in the turn
//! as for any other: `t3:p1a:crunch:p2b:damage`, or `t3:p1a:crunch#2:…` for a second.

use ps_data::MoveCategory;

use crate::battle::Battle;
use crate::move_result;
use crate::moves;
use crate::targets;
use crate::use_move;
use crate::{Effect, MoveId, PokemonId, StepError};

/// Has `user` use `id` from inside the move `source` it's using.
///
/// # Errors
///
/// If the engine can't use the called move, naming it, or anything it does fails.
pub(crate) fn use_from(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    source: MoveId,
) -> Result<(), StepError> {
    let Some(position) = battle.state.position(user) else {
        return Ok(());
    };
    let mut usable = moves::usable(battle, id)?;
    usable.source = Some(source);
    // Showdown copies Prankster's boost from the move that called it. That move is
    // always one used as chosen, since Copycat and Sleep Talk can't call each other, so
    // it was boosted if it's a status move.
    let caller = battle.patch.moves[source.as_str()].category;
    usable.prankster_boosted = Some(caller == MoveCategory::Status);
    // Showdown's `useMove` starts the user's result for the turn again.
    move_result::begin(battle, user);
    // It's the same user, so it ignores abilities just as the move that called it did.
    battle.start_active_move(user, id);
    let next_use = battle.next_use(position, Effect::Move(id).name());
    let aim = targets::aim_called(battle, user, id, next_use)?;
    let (usable, _) = use_move::use_inner(battle, usable, user, position, aim, false)?;
    // Unless Magic Bounce sent it back, whose move is then Showdown's active move
    // (`bounced_move.rs`).
    battle.used_inside.get_or_insert(usable);
    Ok(())
}
