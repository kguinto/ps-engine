//! The game data for each patch, built once and kept.
//!
//! ps-data builds a patch's tables afresh on every call to `ps_data::patch`, which is
//! too slow to do on every step. This builds every patch's the first time any is
//! needed, and keeps them for the life of the process. They never change.

use std::sync::OnceLock;

use ps_data::{Patch, PatchId};

/// The data for a patch a battle is played in.
///
/// # Panics
///
/// If `id` isn't one of ps-data's patches, which can't happen for a battle's own patch.
pub(crate) fn patch(id: PatchId) -> &'static Patch {
    static PATCHES: OnceLock<Vec<Patch>> = OnceLock::new();
    PATCHES
        .get_or_init(|| {
            ps_data::data()
                .patches
                .iter()
                .map(|info| ps_data::patch(info.id).expect("ps-data lists its own patches"))
                .collect()
        })
        .iter()
        .find(|patch| patch.id == id)
        .expect("a battle's patch is one of ps-data's")
}
