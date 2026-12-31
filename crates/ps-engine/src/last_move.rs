//! What's kept of the moves used: each Pokémon's last move and where it was aimed, and
//! the move used last in the battle.
//!
//! A Pokémon's last move is written once a chosen move has taken its PP, or would have
//! for a locked move, as Showdown's `moveUsed`, which a move used from inside another
//! skips (`called_move.rs`). With it goes where the move was aimed, Showdown's
//! `lastMoveTargetLoc`, which Instruct aims the move at again (`moves/instruct.rs`), as do
//! a locked move (`turn_choice.rs`) and a two-turn move as it charges (`two_turn.rs`): the
//! position chosen for it, or for a move with none chosen, the foe picked for it as the
//! choice was made (`first_pick.rs`), or else the one it was aimed at. Showdown keeps the
//! position its user chose, or that was picked for it as the choice was made, even when
//! the move went elsewhere, as after that foe fainted; a move aimed at its user, a side
//! or everyone near it is aimed again wherever it's kept, so for those nothing is.
//!
//! The battle's last move, Showdown's `battle.lastMove`, which Copycat uses
//! (`moves/copycat.rs`), is the move active as an action ends: the move used from inside
//! another if there was one, as by Sleep Talk. Showdown sets it as it clears the active
//! move after each action, unless the move was stopped before it was used, as by sleep
//! or for want of PP, which clears it earlier (`use_move.rs`). A Future Sight landing
//! clears it too, so it never counts (`moves/futuresight.rs`). Nothing clears the battle's
//! last move: it lasts through switching and from turn to turn.
//!
//! The last move a Pokémon set out to use, Showdown's `lastMoveUsed`, which Conversion 2
//! reads (`moves/conversion2.rs`), is noted apart ([`set_out`]): as the move starts to be
//! used, before anything can stop it, a move used from inside another included, with
//! the type `ModifyType` gave it, as Showdown reads the type of the move it keeps after
//! that has changed it. Leaving the field clears it.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::moves::Usable;
use crate::targets::Aim;
use crate::{MoveId, PokemonId, Position, TypeName};

/// A move a Pokémon set out to use, as it was used: Showdown's `lastMoveUsed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MoveUsed {
    /// The move.
    pub id: MoveId,
    /// Its type as it was used, once `ModifyType` had changed it; `None` for Struggle,
    /// which is typeless.
    pub kind: Option<TypeName>,
}

/// Notes that `user` set out to use a move, as Showdown's `useMoveInner` does.
pub(crate) fn set_out(battle: &mut Battle<'_>, user: PokemonId, usable: &Usable) {
    let last = MoveUsed {
        id: usable.id,
        kind: usable.kind,
    };
    battle.write_last_move_used(user, Some(last));
}

/// Notes that `user` used `id`, as it takes PP: its last move, and where it was aimed,
/// from the position chosen or picked as the choice was made, if any, and the aim.
pub(crate) fn used(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    aim: &Aim,
) {
    battle.write_last_move(user, Some(id));
    let aimed = chosen.or_else(|| {
        aim.undrawn
            .as_ref()
            .and_then(|undrawn| battle.state.position(undrawn.target))
    });
    battle.write_last_move_target(user, aimed);
}

impl Battle<'_> {
    /// Ends the action's move, if one is still active, making it the battle's last move:
    /// Showdown's `clearActiveMove` as an action ends.
    pub(crate) fn end_action_move(&mut self) {
        if let Some(active) = self.active_move {
            self.write_battle_last_move(Some(active.id));
        }
        self.clear_active_move();
    }
}
