//! Magma Armor: its holder can't be frozen.
//!
//! It makes its holder immune to freezing (Showdown's `onImmunity`, run by the event
//! runner, `status_immunity.rs`), which says nothing, unlike the abilities that refuse a
//! status as it's about to start. A holder that's frozen anyway is thawed at the next
//! check for waiting effects (`onUpdate`): `-activate|p1a: Camerupt|ability: Magma
//! Armor`, then its cure (`one_status.rs`).

use super::one_status;
use crate::StatusId;
use crate::effects::{Hook, Hooks};
use crate::status_immunity::{Immunity, ImmunityTo};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            one_status::cure(battle, holder, "magmaarmor", |status| {
                status == StatusId::Frz
            });
            Ok(())
        },
    }),
    immunity: Some(Immunity {
        priority: 0,
        run: |_, _, _, to| to == ImmunityTo::Status(StatusId::Frz),
    }),
    ..Hooks::NONE
};
