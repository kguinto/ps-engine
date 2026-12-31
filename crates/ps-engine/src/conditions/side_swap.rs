//! Swapping some of the two sides' conditions, as Court Change does
//! (`moves/courtchange.rs`): the only operation that moves a condition from one holder to
//! another rather than copying it, so it lives with the others that change conditions.
//!
//! Each condition keeps its state as it moves: its own, the turns it has left and when
//! it started ([`StartOrder`](super::StartOrder)), so it counts down and is sorted at the
//! end of the turn as it would have been. Showdown takes the user's side's away, then the
//! foe's, then adds the user's after whatever the foe's side kept, then the foe's after
//! whatever the user's kept, each in the order it was in. The trace shows each ending on
//! one side and starting on the other.

use super::{At, ConditionKind, SideCondition, Writer};
use crate::SideId;
use crate::battle::Battle;
use crate::trace::ConditionChange;

impl Battle<'_> {
    /// Moves each condition whose id is in `ids`, on `side` or its foe's, to the other
    /// side. Says whether any moved.
    pub(crate) fn swap_side_conditions(&mut self, side: SideId, ids: &[&str]) -> bool {
        let taken = [side, side.foe()].map(|from| {
            let moving: Vec<_> = self
                .state
                .side(from)
                .conditions()
                .iter()
                .filter(|state| ids.contains(&state.condition().id()))
                .cloned()
                .collect();
            for state in &moving {
                self.remove_condition(At::Side(from, state.condition().id()));
            }
            (from, moving)
        });
        let moved = taken.iter().any(|(_, moving)| !moving.is_empty());
        for (from, moving) in taken {
            let to = from.foe();
            for state in moving {
                let id = SideCondition::id(state.condition());
                self.state
                    .side_conditions_mut(to, Writer::new())
                    .push(state);
                self.trace_condition(At::Side(to, id), ConditionChange::Started);
            }
        }
        moved
    }
}
