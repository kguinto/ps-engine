//! Limber: its holder can't be paralyzed.
//!
//! It keeps paralysis off, and cures it, as the abilities that keep one status off do
//! (`one_status.rs`).

use super::one_status;
use crate::StatusId;
use crate::effects::{Hook, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            one_status::cure(battle, holder, ID, paralysis);
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| Ok(one_status::refuse(battle, attempt, ID, paralysis))),
    ..Hooks::NONE
};

const ID: &str = "limber";

fn paralysis(status: StatusId) -> bool {
    status == StatusId::Par
}
