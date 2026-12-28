//! Lists how each older patch's Showdown code differs from the newest patch's, for
//! `cargo xtask parity showdown-changes --older`, so the maintainer can say, for each difference,
//! whether the game changed or Showdown was fixed (#67, #537).
//!
//! The functions are those `showdown-changes` checks (`showdown_changes.rs`), listed from each
//! build with its own patch's regulation, so a rule only one regulation has shows on one side.
//! They're compared by hash, as the check does, so a change to only a comment or to spacing
//! counts as it does there. The effects are the pinned ps-data's, which has every patch's: an
//! older build lacks some, such as an ability added since, and those are skipped and named,
//! and their functions are counted and listed apart from the newest's other functions.
//!
//! For each older patch that's built, it prints how many functions are the same, the functions
//! that differ, and those that only one side has, then links to GitHub's diff between the two
//! commits and writes each function that differs or is only on one side into
//! `.cache/parity/older-patch-changes/<patch>/`, the older build's under `before` and the
//! newest's under `after`, for `git diff --no-index`. It's a report: it fails only when a build
//! can't be listed, never on a difference, and writes nothing that's committed.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

use parity_files::Versions;

use crate::change_report::save;
use crate::code_hashes::{Key, hash};
use crate::{repo, showdown, showdown_changes};

/// How an older build's functions differ from the newest's, each list sorted by key.
struct Difference {
    /// How many functions both have, with the same hash.
    same: usize,
    /// Functions in both whose hash differs.
    differ: Vec<Key>,
    /// Functions only the older build has.
    only_older: Vec<Key>,
    /// Functions only the newest build has, of effects the older build has, or that aren't
    /// ps-data's, such as the battle engine's.
    only_newest: Vec<Key>,
    /// Functions of the effects ps-data has that the older build lacks, so only the newest's.
    of_absent: Vec<Key>,
}

impl Difference {
    /// The difference, given the effects that the older build lacks, which `absent` names.
    fn between(
        older: &BTreeMap<Key, String>,
        newest: &BTreeMap<Key, String>,
        absent: &[String],
    ) -> Self {
        let mut difference = Self {
            same: 0,
            differ: Vec::new(),
            only_older: Vec::new(),
            only_newest: Vec::new(),
            of_absent: Vec::new(),
        };
        for (key, source) in older {
            match newest.get(key) {
                Some(now) if hash(now) == hash(source) => difference.same += 1,
                Some(_) => difference.differ.push(key.clone()),
                None => difference.only_older.push(key.clone()),
            }
        }
        let (of_absent, only_newest) = newest
            .keys()
            .filter(|key| !older.contains_key(*key))
            .cloned()
            .partition(|(effect, _)| absent.contains(effect));
        difference.of_absent = of_absent;
        difference.only_newest = only_newest;
        difference
    }

    /// The lists, under headings that name the patches, with each effect's functions on one
    /// line.
    fn report(&self, older: &str, newest: &str) -> String {
        let mut text = String::new();
        for (heading, keys) in [
            ("differ".to_owned(), &self.differ),
            (format!("only in {older}"), &self.only_older),
            (format!("only in {newest}"), &self.only_newest),
            (
                format!("functions of effects absent from {older}'s build, so only in {newest}"),
                &self.of_absent,
            ),
        ] {
            if keys.is_empty() {
                continue;
            }
            let _ = writeln!(text, "{heading}:");
            let mut by_effect: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for (effect, name) in keys {
                by_effect.entry(effect).or_default().push(name);
            }
            for (effect, names) in by_effect {
                let _ = writeln!(text, "  {effect}: {}", names.join(", "));
            }
        }
        text
    }
}

/// Compares every older patch's build that's built with the newest patch's, and says which
/// aren't built.
pub fn compare() -> Result<(), String> {
    let versions = Versions::read(&repo())?;
    let (newest_version, newest_dir) = showdown::newest()?;
    let newest_patch = versions
        .iter()
        .last()
        .map(|(patch, _)| patch.to_owned())
        .ok_or("versions.toml lists no patch")?;
    let newest = showdown_changes::list(&newest_dir, &newest_version.regulation)?;
    let folder = repo().older_patch_changes();
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let older_patches: Vec<_> = versions
        .iter()
        .filter(|(patch, _)| *patch != newest_patch)
        .collect();
    let mut not_built = Vec::new();
    for (patch, version) in older_patches {
        let Some(dir) = showdown::built_commit(&version.commit) else {
            not_built.push(patch);
            continue;
        };
        let (older, absent) = showdown_changes::list_skipping_absent(&dir, &version.regulation)?;
        let difference = Difference::between(&older, &newest, &absent);
        let absent_effects = match absent.len() {
            0 => "effects".to_owned(),
            1 => "the 1 effect".to_owned(),
            n => format!("the {n} effects"),
        };
        println!(
            "{patch} ({}, {}) against {newest_patch} ({}, {}), in functions: {} the same, {} \
             differ, {} only in {patch}, {} only in {newest_patch}, {} in {absent_effects} \
             absent from {patch}'s build",
            version.regulation,
            showdown::short(&dir),
            newest_version.regulation,
            showdown::short(&newest_dir),
            difference.same,
            difference.differ.len(),
            difference.only_older.len(),
            difference.only_newest.len(),
            difference.of_absent.len(),
        );
        if !absent.is_empty() {
            println!(
                "effects absent from {patch}'s build, so skipped: {}",
                absent.join(", ")
            );
        }
        print!("{}", difference.report(patch, &newest_patch));
        println!(
            "Showdown's changes: https://github.com/smogon/pokemon-showdown/compare/{}...{}",
            version.commit, newest_version.commit
        );
        let patch_folder = folder.join(patch);
        let keys = difference
            .differ
            .iter()
            .chain(&difference.only_older)
            .chain(&difference.only_newest)
            .chain(&difference.of_absent);
        let mut written = 0;
        for key in keys {
            if let Some(source) = older.get(key) {
                save(&patch_folder.join("before"), key, source)?;
            }
            if let Some(source) = newest.get(key) {
                save(&patch_folder.join("after"), key, source)?;
            }
            written += 1;
        }
        if written > 0 {
            println!(
                "{written} functions, {patch}'s before {newest_patch}'s: git diff --no-index \
                 {0}/before {0}/after",
                patch_folder.display()
            );
        }
        println!();
    }
    if !not_built.is_empty() {
        println!(
            "not built, so not compared: {} (run `cargo xtask showdown fetch all`)",
            not_built.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_are_the_same_differ_or_are_on_one_side() {
        let key = |effect: &str, name: &str| (effect.to_owned(), name.to_owned());
        let older = BTreeMap::from([
            (key("item:a", "same"), "f() {  return 1; }".to_owned()),
            (key("item:a", "changed"), "f() { return 1; }".to_owned()),
            (key("item:b", "old"), "f() { return 1; }".to_owned()),
            (key("item:b", "older"), "f() { return 1; }".to_owned()),
        ]);
        let newest = BTreeMap::from([
            (key("item:a", "same"), "f() { return 1; }".to_owned()),
            (key("item:a", "changed"), "f() { return 2; }".to_owned()),
            (key("item:c", "new"), "f() { return 1; }".to_owned()),
            (key("item:d", "added"), "f() { return 1; }".to_owned()),
        ]);
        let difference = Difference::between(&older, &newest, &["item:d".to_owned()]);
        assert_eq!(
            difference.same, 1,
            "only spacing differs, which isn't hashed"
        );
        assert_eq!(difference.differ, [key("item:a", "changed")]);
        assert_eq!(
            difference.only_older,
            [key("item:b", "old"), key("item:b", "older")]
        );
        assert_eq!(difference.only_newest, [key("item:c", "new")]);
        assert_eq!(difference.of_absent, [key("item:d", "added")]);
        assert_eq!(
            difference.report("4.11", "12.2"),
            "differ:\n  item:a: changed\nonly in 4.11:\n  item:b: old, older\nonly in 12.2:\n  \
             item:c: new\nfunctions of effects absent from 4.11's build, so only in 12.2:\n  \
             item:d: added\n"
        );
    }
}
