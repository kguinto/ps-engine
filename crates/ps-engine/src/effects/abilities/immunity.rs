//! Immunity: its holder can't be poisoned, badly or not.
//!
//! It keeps poison and toxic poison off, and cures them, as the abilities that keep one
//! status off do (`one_status.rs`): a holder poisoned anyway, as one hit while a move
//! with Mold Breaker ignored its ability would be, is cured at the next check for
//! waiting effects.

use super::one_status;
use crate::StatusId;
use crate::effects::{Hook, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            one_status::cure(battle, holder, ID, poison);
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| Ok(one_status::refuse(battle, attempt, ID, poison))),
    ..Hooks::NONE
};

const ID: &str = "immunity";

fn poison(status: StatusId) -> bool {
    matches!(status, StatusId::Psn | StatusId::Tox)
}
