//! Facade: twice as strong when its user has a status condition other than sleep.
//!
//! Its own `onBasePower` doubles it, sorted with the user's other handlers in the
//! `BasePower` event (`damage/base_power.rs`). A burn doesn't halve its damage, as it
//! does other physical attacks' (`damage.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};
use crate::{MoveId, StatusId};

/// Its own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| {
            let status = battle.state.pokemon(hit.user).status();
            Ok((status.is_some_and(|status| status != StatusId::Slp)).then_some(Modifier::DOUBLE))
        },
    }),
    ..Hooks::NONE
};

/// Whether a move is Facade, which its user's burn doesn't weaken (`damage.rs`).
pub(crate) fn ignores_burn(id: MoveId) -> bool {
    id.as_str() == "facade"
}
