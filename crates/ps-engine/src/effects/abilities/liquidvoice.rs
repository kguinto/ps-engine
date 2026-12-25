//! Liquid Voice: its holder's sound moves, as their `sound` flag marks them, become Water
//! moves as they're used, status moves too (`onModifyType`, at priority -1, in
//! `modify_type.rs`), with no change to their power. Showdown leaves a Dynamaxed holder's
//! alone, which can't happen in Champions.

use crate::TypeName;
use crate::effects::Hooks;
use crate::modify_type::ModifyType;
use ps_data::MoveFlag;

pub(super) const HOOKS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: -1,
        run: |_, _, usable| {
            if usable.data.flags.contains(&MoveFlag::Sound) {
                usable.kind = Some(TypeName::Water);
            }
        },
    }),
    ..Hooks::NONE
};
