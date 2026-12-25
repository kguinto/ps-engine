//! Water Veil: its holder can't be burned.
//!
//! It keeps burn off, and cures it, as the abilities that keep one status off do
//! (`one_status.rs`).

use super::one_status;
use crate::StatusId;
use crate::effects::{Hook, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            one_status::cure(battle, holder, ID, burn);
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| Ok(one_status::refuse(battle, attempt, ID, burn))),
    ..Hooks::NONE
};

const ID: &str = "waterveil";

fn burn(status: StatusId) -> bool {
    status == StatusId::Brn
}
