//! Magic Bounce: sends a status move with the `reflectable` flag, such as Thunder Wave
//! or Stealth Rock, back at its user, by using it from the holder instead
//! (`bounced_move.rs`). The move then does nothing to the holder, and its user's move
//! fails without a `-fail` line, as Showdown's handlers answer `null`.
//!
//! A move aimed at the holder is sent back by its `onTryHit`, at priority 1, so after
//! Protect and Psychic Terrain (`try_hit.rs`), unless the holder uses it on itself. A move
//! aimed at the holder's side, as hazards are, is sent back by its `onAllyTryHitSide`
//! (`try_hit_side.rs`), unless the holder's own side uses it. Neither sends back a move
//! that was sent back already, nor works while the Pokémon the move is aimed at is in the
//! middle of a two-turn move such as Dig: the holder for `onTryHit`, but for
//! `onAllyTryHitSide` the Pokémon on the left of the holder's side, which Showdown passes
//! as the event's target. Mold Breaker's moves ignore it, as it's breakable
//! (`broken_abilities.rs`).
//!
//! In a free-for-all, Showdown also marks a hazard sent back so that no other side's
//! Magic Bounce sends it back too; Champions has no free-for-all.

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::bounced_move;
use crate::effects::Hooks;
use crate::moves::Usable;
use crate::semi_invulnerable::semi_invulnerable;
use crate::trace::Bearer;
use crate::try_hit::TryHit;
use crate::try_hit_side::AllyTryHitSide;
use crate::{Position, Slot};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 1,
        run: |battle, _, at| {
            if at.target == at.user
                || !reflects(at.usable)
                || semi_invulnerable(battle.state.pokemon(at.target))
            {
                return Ok(true);
            }
            bounced_move::bounce(battle, at.target, at.user, at.usable)?;
            Ok(false)
        },
    }),
    ally_try_hit_side: Some(AllyTryHitSide {
        priority: 0,
        run: |battle, holder, side_move| {
            let Bearer::Pokemon(holder) = holder else {
                return Ok(true);
            };
            if side_move.side == side_move.user.side
                || !reflects(side_move.usable)
                || left_semi_invulnerable(battle, side_move.side)
            {
                return Ok(true);
            }
            bounced_move::bounce(battle, holder, side_move.user, side_move.usable)?;
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

/// Whether Magic Bounce sends the move back: it's reflectable, and hasn't been sent back
/// already.
fn reflects(usable: &Usable) -> bool {
    usable.bounced.is_none() && usable.data.flags.contains(&MoveFlag::Reflectable)
}

/// Whether the Pokémon on the left of `side`, Showdown's target for `TryHitSide`, is in
/// the middle of a two-turn move such as Dig.
fn left_semi_invulnerable(battle: &Battle<'_>, side: crate::SideId) -> bool {
    battle
        .state
        .at(Position::new(side, Slot::A))
        .is_some_and(|left| semi_invulnerable(battle.state.pokemon(left)))
}
