//! Which scenarios test the battle engine and which test effects, and how many of each
//! match, for the status page and the comment on a pull request.
//!
//! A scenario's kind comes from its folder in `parity/scenarios/`, the part of its path
//! before the first `/`. Effect scenarios are most of them and few match while most
//! effects are unported, so counting them together hides a change to the battle engine
//! itself. [`FOLDERS`] is a fixed list rather than a guess from the folder's name: a new
//! folder has to be added to it, and [`unknown_folders`] is how the check says so.
//!
//! A status from before a folder was added or removed can still have scenarios in a folder
//! that isn't listed. They count in the overall total but in neither kind.

use std::collections::{BTreeMap, BTreeSet};

/// What a scenario tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenarioKind {
    /// How a battle is played: starting it, turns, attacks and choices.
    BattleEngine,
    /// One ability, item, move, condition or Mega Stone.
    Effects,
}

impl ScenarioKind {
    /// The row that counts all of this kind, such as `Battle engine scenarios matched`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::BattleEngine => "Battle engine scenarios matched",
            Self::Effects => "Effect scenarios matched",
        }
    }
}

/// Every folder in `parity/scenarios/`, with its kind, in the order the pages show them.
pub const FOLDERS: [(&str, ScenarioKind); 9] = [
    ("start", ScenarioKind::BattleEngine),
    ("turn", ScenarioKind::BattleEngine),
    ("attack", ScenarioKind::BattleEngine),
    ("choice", ScenarioKind::BattleEngine),
    ("ability", ScenarioKind::Effects),
    ("item", ScenarioKind::Effects),
    ("move", ScenarioKind::Effects),
    ("condition", ScenarioKind::Effects),
    ("mega-stone", ScenarioKind::Effects),
];

/// The folder of a scenario's path: `turn` for `turn/leftovers-fastest-first`.
fn folder(path: &str) -> &str {
    path.split_once('/').map_or(path, |(folder, _)| folder)
}

/// Folders of these scenarios that aren't in [`FOLDERS`], each once, sorted.
#[must_use]
pub fn unknown_folders<'a>(paths: impl IntoIterator<Item = &'a String>) -> BTreeSet<String> {
    paths
        .into_iter()
        .map(|path| folder(path))
        .filter(|folder| !FOLDERS.iter().any(|(known, _)| known == folder))
        .map(str::to_owned)
        .collect()
}

/// How many scenarios match, of how many.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// How many match.
    pub matched: usize,
    /// How many there are.
    pub of: usize,
}

impl Count {
    fn add(&mut self, matched: bool) {
        self.matched += usize::from(matched);
        self.of += 1;
    }
}

impl std::fmt::Display for Count {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} of {}", self.matched, self.of)
    }
}

/// The rows the pages show for scenarios, with their counts: the overall total, then each
/// kind's subtotal followed by its folders.
///
/// `is_match` says whether a scenario's verdict is a match.
#[must_use]
pub fn rows(
    scenarios: &BTreeMap<String, String>,
    is_match: impl Fn(&str) -> bool,
) -> Vec<(String, Count)> {
    let mut total = Count::default();
    let mut by_folder: BTreeMap<&str, Count> = BTreeMap::new();
    for (path, verdict) in scenarios {
        let matched = is_match(verdict);
        total.add(matched);
        by_folder.entry(folder(path)).or_default().add(matched);
    }
    let mut rows = vec![("Scenarios matched".to_owned(), total)];
    for kind in [ScenarioKind::BattleEngine, ScenarioKind::Effects] {
        let folders: Vec<_> = FOLDERS
            .iter()
            .filter(|(_, of)| *of == kind)
            .map(|(name, _)| (*name, by_folder.get(name).copied().unwrap_or_default()))
            .collect();
        let subtotal = folders
            .iter()
            .fold(Count::default(), |sum, (_, count)| Count {
                matched: sum.matched + count.matched,
                of: sum.of + count.of,
            });
        rows.push((kind.label().to_owned(), subtotal));
        for (name, count) in folders {
            rows.push((format!("&emsp;in `{name}/`"), count));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenarios(paths: &[(&str, &str)]) -> BTreeMap<String, String> {
        paths
            .iter()
            .map(|(path, verdict)| ((*path).to_owned(), (*verdict).to_owned()))
            .collect()
    }

    #[test]
    fn scenarios_are_counted_by_folder_and_kind() {
        let scenarios = scenarios(&[
            ("turn/a", "match"),
            ("turn/b", "mismatch"),
            ("start/a", "match"),
            ("ability/a", "unported"),
            ("gone/a", "match"),
        ]);
        let rows = rows(&scenarios, |verdict| verdict == "match");
        let count = |label: &str| rows.iter().find(|(l, _)| l == label).unwrap().1.to_string();
        assert_eq!(count("Scenarios matched"), "3 of 5");
        assert_eq!(count("Battle engine scenarios matched"), "2 of 3");
        assert_eq!(count("&emsp;in `turn/`"), "1 of 2");
        assert_eq!(count("Effect scenarios matched"), "0 of 1");
        assert_eq!(count("&emsp;in `item/`"), "0 of 0");
        // The total, two subtotals and every folder.
        assert_eq!(rows.len(), 3 + FOLDERS.len());
    }

    #[test]
    fn a_folder_not_listed_is_found_once() {
        let scenarios = scenarios(&[("turn/a", ""), ("new/a", ""), ("new/b", ""), ("x", "")]);
        let unknown: Vec<_> = unknown_folders(scenarios.keys()).into_iter().collect();
        assert_eq!(unknown, ["new", "x"]);
        // Even when the paths aren't in order.
        let paths = ["x/a", "new/a", "x/b"].map(str::to_owned);
        let unknown: Vec<_> = unknown_folders(&paths).into_iter().collect();
        assert_eq!(unknown, ["new", "x"]);
    }
}
