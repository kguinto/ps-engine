//! Which regulations Showdown plays on a mod of their own, and refusing them.
//!
//! When a new regulation arrives, Showdown can keep the one before it playable by
//! moving its formats from the `champions` mod to one of its own, such as
//! `championsregma`. That mod inherits `champions` and overrides some moves,
//! abilities and items with the older behavior, so a battle in the older
//! regulation runs the older code even on the newer patch. The engine keys its
//! older-patch differences on the patch alone, so it would run the newer patch's code
//! there. Until it keys them on the regulation's mod too, [`check`] refuses those
//! battles with [`SpecError::OwnMod`].
//!
//! ps-data doesn't say which mod a format uses, so the table is written here from
//! each patch's Showdown build (the commits are in `parity/versions.toml`). A
//! regulation Showdown has no format for in a patch isn't listed: ps-data doesn't
//! list the regulation as played there either, which gives
//! [`SpecError::NotPlayed`].
//!
//! The table holds only what has been read: [`CHECKED_THROUGH`] is the newest patch
//! whose build it was checked against, and no entry reaches past it. A regulation
//! in a newer patch passes this check, and a test fails while ps-data has a patch
//! newer than [`CHECKED_THROUGH`], so a new patch can't skip the reading.

use ps_data::PatchId;

use crate::{RegulationId, SpecError};

/// A run of patches whose Showdown plays a regulation on its own mod.
struct OwnMod {
    /// The regulation, by name.
    regulation: &'static str,
    /// Showdown's mod for it.
    name: &'static str,
    /// The first patch that plays it on the mod.
    from: PatchId,
    /// The first patch after that has no format for it. `None` while the newest
    /// patch checked still plays it on the mod: the run then ends at
    /// [`CHECKED_THROUGH`].
    until: Option<PatchId>,
}

const fn patch(year: u16, month: u8, day: u8) -> PatchId {
    PatchId { year, month, day }
}

/// The newest patch whose Showdown build [`OWN_MODS`] was checked against. When a
/// new patch arrives, read its build's `config/formats.ts`, update [`OWN_MODS`] and
/// move this to it; a test fails until then.
const CHECKED_THROUGH: PatchId = patch(2026, 12, 2);

/// Every run of patches in which Showdown plays a regulation on its own mod. Every
/// other format Champions battles use is on `champions` itself.
const OWN_MODS: [OwnMod; 2] = [
    // 2026.6.17 (81c39fb), `config/formats.ts` 267-301: the M-A formats have
    // `mod: 'championsregma'`. 2026.9.9 (75b873f) has no M-A format.
    OwnMod {
        regulation: "M-A",
        name: "championsregma",
        from: patch(2026, 6, 17),
        until: Some(patch(2026, 9, 9)),
    },
    // 2026.9.9 (75b873f), `config/formats.ts` 292-333, and 2026.12.2 (24c80ee),
    // 4888-4900: the M-B formats have `mod: 'championsregmb'`. M-C stays on
    // `champions` on 2026.12.2 (285-325).
    OwnMod {
        regulation: "M-B",
        name: "championsregmb",
        from: patch(2026, 9, 9),
        until: None,
    },
];

/// Refuses a battle whose regulation Showdown plays on its own mod in the patch.
///
/// # Errors
///
/// [`SpecError::OwnMod`], naming the regulation, the patch and the mod.
pub(crate) fn check(regulation: RegulationId, patch: PatchId) -> Result<(), SpecError> {
    match OWN_MODS.iter().find(|own| {
        own.regulation == regulation.as_str()
            && own.from <= patch
            && match own.until {
                Some(until) => patch < until,
                // Ending at the newest patch checked, rather than running on, keeps a
                // later patch that drops the format from being refused as `OwnMod`
                // instead of `NotPlayed`.
                None => patch <= CHECKED_THROUGH,
            }
    }) {
        Some(own) => Err(SpecError::OwnMod {
            regulation,
            patch,
            showdown_mod: own.name,
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(regulation: &str, patch: &str) -> Result<(), SpecError> {
        check(
            RegulationId::new(regulation).unwrap(),
            patch.parse().unwrap(),
        )
    }

    #[test]
    fn an_older_regulation_on_its_own_mod_is_refused() {
        for (regulation, patch, showdown_mod) in [
            ("M-A", "2026.6.17", "championsregma"),
            ("M-B", "2026.9.9", "championsregmb"),
            ("M-B", "2026.12.2", "championsregmb"),
        ] {
            assert_eq!(
                checked(regulation, patch),
                Err(SpecError::OwnMod {
                    regulation: RegulationId::new(regulation).unwrap(),
                    patch: patch.parse().unwrap(),
                    showdown_mod,
                }),
                "{regulation} on {patch}"
            );
        }
    }

    #[test]
    fn a_regulation_on_champions_itself_passes() {
        for (regulation, patch) in [
            ("M-A", "2026.4.11"),
            ("M-B", "2026.6.17"),
            ("M-C", "2026.9.9"),
            ("M-C", "2026.12.2"),
            ("M-D", "2026.12.2"),
            // No format at all: ps-data refuses it as not played instead.
            ("M-A", "2026.9.9"),
            // Past the newest patch checked, the table claims nothing.
            ("M-B", "2027.1.1"),
        ] {
            assert_eq!(
                checked(regulation, patch),
                Ok(()),
                "{regulation} on {patch}"
            );
        }
    }

    #[test]
    fn the_table_was_checked_against_ps_datas_newest_patch() {
        let newest = ps_data::latest().id;
        assert!(
            newest <= CHECKED_THROUGH,
            "ps-data has patch {newest}, newer than {CHECKED_THROUGH}, the newest patch \
             OWN_MODS was checked against. Read {newest}'s Showdown build's \
             config/formats.ts for regulations on a mod of their own, update OWN_MODS in \
             crates/ps-engine/src/regulation_mod.rs to match, and set CHECKED_THROUGH to \
             {newest}"
        );
    }

    #[test]
    fn the_table_names_regulations_and_patches_ps_data_has() {
        let patches: Vec<PatchId> = ps_data::data().patches.iter().map(|p| p.id).collect();
        for own in &OWN_MODS {
            assert!(
                RegulationId::new(own.regulation).is_some(),
                "{}",
                own.regulation
            );
            for id in [Some(own.from), own.until].into_iter().flatten() {
                assert!(patches.contains(&id), "{id}");
                assert!(id <= CHECKED_THROUGH, "{id}");
            }
        }
        assert!(patches.contains(&CHECKED_THROUGH), "{CHECKED_THROUGH}");
    }
}
