//! Vital Spirit: its holder can't fall asleep, or be made drowsy by Yawn.
//!
//! It works as Insomnia does: it keeps sleep off and cures it as the abilities that keep
//! one status off do, and refuses Yawn's drowsiness (`one_status.rs`). Rest checks for
//! it itself (`moves/rest.rs`).

use super::one_status;
use crate::StatusId;
use crate::effects::{Hook, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            one_status::cure(battle, holder, ID, sleep);
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| Ok(one_status::refuse(battle, attempt, ID, sleep))),
    try_add_volatile: Some(|battle, _, attempt| Ok(one_status::refuse_yawn(battle, attempt, ID))),
    ..Hooks::NONE
};

const ID: &str = "vitalspirit";

fn sleep(status: StatusId) -> bool {
    status == StatusId::Slp
}
