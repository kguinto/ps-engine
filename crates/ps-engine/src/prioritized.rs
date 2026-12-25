//! A move action moved to the front of the turn's queue by another move, as Round moves
//! up the next Pokémon to use Round: Showdown's `prioritizeAction`.
//!
//! While a move is being used, the battle holds the move actions still to come in the
//! order the queue was last sorted ([`Battle::queue`], set by `turn.rs`). A move that
//! moves one up marks it with itself ([`MovedUp`]) and puts it first. Once the move's
//! action is over, `turn.rs` copies the mark onto its own list of actions
//! ([`carry_over`]), and the next sort puts a marked action ahead of every other move,
//! as Showdown gives it the `order` of 3, ahead of the moves' 200. The rest are sorted as
//! usual.
//!
//! The marked action comes from that move, Showdown's `sourceEffect` for it: its `move`
//! line ends `[from] move: Round`, Round's power reads it (`moves/round.rs`), and it
//! inherits the move's `ignoreAbility`, so it ignores abilities if the Pokémon that moved
//! it up has Mold Breaker (`use_move.rs`). The mark is part of the saved queue when a turn
//! stops partway, as for Emergency Exit (`state.rs`).

use serde::{Deserialize, Serialize};

use crate::MoveId;
use crate::battle::Battle;
use crate::use_move::{Chosen, MoveAction};

/// The move that moved an action up, as its active move was then.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MovedUp {
    /// The move.
    pub by: MoveId,
    /// Whether it ignored others' breakable abilities: Showdown's `ignoreAbility`, which
    /// the moved-up move inherits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignores_abilities: bool,
}

impl Battle<'_> {
    /// Moves the first action still to come that uses `id` to the front of the queue,
    /// marked as moved up by the move being used, `by`. Gives whether there was one.
    pub(crate) fn move_up_first_using(&mut self, id: MoveId, by: MoveId) -> bool {
        let Some(place) = self
            .queue
            .iter()
            .position(|action| action.id == Chosen::Move(id))
        else {
            return false;
        };
        let mut action = self.queue.remove(place);
        let ignores_abilities = self
            .active_move
            .is_some_and(|active| active.ignores_abilities);
        action.moved_up = Some(MovedUp {
            by,
            ignores_abilities,
        });
        self.queue.insert(0, action);
        true
    }

    /// Makes the move being used ignore others' breakable abilities if the move that
    /// moved its action up did, as Showdown copies `ignoreAbility` from the source.
    pub(crate) fn inherit_ignored_abilities(&mut self, ignores: bool) {
        if let Some(active) = &mut self.active_move {
            active.ignores_abilities |= ignores;
        }
    }
}

/// Copies the marks of actions moved up during the action just over onto `actions`, the
/// turn's own list, and empties the battle's queue.
pub(crate) fn carry_over(battle: &mut Battle<'_>, actions: &mut [(MoveAction, i8)]) {
    for queued in std::mem::take(&mut battle.queue) {
        if let Some(moved_up) = queued.moved_up
            && let Some((action, _)) = actions
                .iter_mut()
                .find(|(action, _)| action.user == queued.user)
        {
            action.moved_up = Some(moved_up);
        }
    }
}
