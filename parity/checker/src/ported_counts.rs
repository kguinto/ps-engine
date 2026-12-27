//! How many of the effects that Showdown has code for the engine has ported, by kind, for
//! the status page and the comment on a pull request.
//!
//! The engine says how far it has each one (`ps_engine::effects_with_code`): ported, quiet
//! (nothing to do yet in the battles it can play) or unported. Only the effects Champions
//! has are counted that way. An effect that `parity/coverage-excluded.toml` excludes as a
//! whole, for any reason but `left-out`, is counted apart as not in Champions, whatever the
//! engine has of it, so one it handles anyway, such as Teravolt, doesn't push the count past
//! what Champions has. A `left-out` one is in Champions, since a battle can reach it, so it
//! counts with the rest, as a gap until it's ported.
//!
//! `status.json` keeps the counts, so a pull request's comment can compare them with its
//! base. A status from before they were counted has none, and the comment says they weren't
//! measured. One from before they were split by Champions has no `not_in_champions`, and its
//! counts cover every effect with code, so the comment shows them as they were then.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use parity_files::{Exclusion, ExclusionKind};
use ps_engine::Porting;
use serde::{Deserialize, Serialize};

/// The kinds of effect, as `effects-with-code.txt` names them, with their headings, in the
/// order the pages show them.
pub const KINDS: [(&str, &str); 4] = [
    ("ability", "Abilities"),
    ("item", "Items"),
    ("move", "Moves"),
    ("condition", "Conditions"),
];

/// What the table's columns mean, for the status page and the PR comment. Quiet is the one
/// that needs saying, with what's in Champions: the others are what they sound like.
pub const EXPLANATION: &str = "Of the effects that Showdown has code for, those that \
    Champions has: **Ported:** the engine does it. **Unported:** a battle that reaches it \
    stops with an error. **Quiet:** Showdown has code for it, but that code can't do anything \
    yet in the battles the engine plays, so a battle carries on. Each quiet effect is listed \
    with its reason in `QUIET` in `crates/ps-engine/src/effects.rs`, and is ported or checked \
    again as the engine plays more. **Not in Champions:** `parity/coverage-excluded.toml` \
    excludes the whole effect, because no Champions battle can reach it, so it's counted \
    apart, even if the engine has it. One excluded as `left-out` can be reached, so it's \
    counted as in Champions.";

/// How many effects of a kind are ported, quiet and unported, of those in Champions, and
/// how many aren't in Champions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortedCounts {
    /// The engine does what they do.
    pub ported: usize,
    /// They need nothing yet.
    pub quiet: usize,
    /// A battle that reaches one stops.
    pub unported: usize,
    /// Effects with code that no Champions battle can reach, which the three above leave
    /// out. `None` in a status from before they were counted apart, whose three counts
    /// cover every effect with code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_in_champions: Option<usize>,
}

impl PortedCounts {
    fn add(&mut self, porting: Porting) {
        match porting {
            Porting::Ported => self.ported += 1,
            Porting::Quiet => self.quiet += 1,
            Porting::Unported => self.unported += 1,
        }
    }

    fn plus(self, other: Self) -> Self {
        let not_in_champions = match (self.not_in_champions, other.not_in_champions) {
            (None, None) => None,
            (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
        };
        Self {
            ported: self.ported + other.ported,
            quiet: self.quiet + other.quiet,
            unported: self.unported + other.unported,
            not_in_champions,
        }
    }

    /// How many there are in Champions, or in an old status, how many there are.
    #[must_use]
    pub fn total(self) -> usize {
        self.ported + self.quiet + self.unported
    }
}

impl std::fmt::Display for PortedCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ported, {} quiet, of {}",
            self.ported,
            self.quiet,
            self.total()
        )?;
        match self.not_in_champions {
            Some(not) => write!(f, " in Champions ({not} more not in Champions)"),
            None => Ok(()),
        }
    }
}

/// How many of each kind the engine has ported now, by kind, with `excluded` saying which
/// effects aren't in Champions.
#[must_use]
pub fn now(excluded: &[Exclusion]) -> BTreeMap<String, PortedCounts> {
    count(ps_engine::effects_with_code(), excluded)
}

/// Counts `effects` by kind: those that `excluded` keeps out of Champions apart, the rest by
/// how far the engine has them.
fn count<'a>(
    effects: impl IntoIterator<Item = (&'a str, Porting)>,
    excluded: &[Exclusion],
) -> BTreeMap<String, PortedCounts> {
    let not_in_champions: BTreeSet<&str> = excluded
        .iter()
        .filter(|exclusion| exclusion.kind != ExclusionKind::LeftOut)
        .flat_map(|exclusion| exclusion.effects.iter().map(String::as_str))
        .collect();
    let mut counts = BTreeMap::new();
    for (effect, porting) in effects {
        let kind = effect.split_once(':').map_or(effect, |(kind, _)| kind);
        let counted = counts
            .entry(kind.to_owned())
            .or_insert_with(|| PortedCounts {
                not_in_champions: Some(0),
                ..PortedCounts::default()
            });
        if not_in_champions.contains(effect) {
            *counted.not_in_champions.get_or_insert(0) += 1;
        } else {
            counted.add(porting);
        }
    }
    counts
}

/// A row for all effects, then one for each kind.
fn rows(counts: &BTreeMap<String, PortedCounts>) -> Vec<(String, PortedCounts)> {
    // A kind with no effects is counted as split, like the rest, unless none is.
    let split = counts.values().any(|c| c.not_in_champions.is_some());
    let empty = PortedCounts {
        not_in_champions: split.then_some(0),
        ..PortedCounts::default()
    };
    let of = |kind: &str| counts.get(kind).copied().unwrap_or(empty);
    let all = counts.values().fold(empty, |a, b| a.plus(*b));
    let mut rows = vec![("Effects with code".to_owned(), all)];
    rows.extend(
        KINDS
            .iter()
            .map(|(kind, title)| (format!("&emsp;{title}"), of(kind))),
    );
    rows
}

/// The status page's section: a row for all effects, then one for each kind.
#[must_use]
pub fn to_markdown(counts: &BTreeMap<String, PortedCounts>) -> String {
    let mut page = format!("\n## Effects ported\n\n{EXPLANATION}\n\n");
    if counts.is_empty() {
        return page + "Not counted.\n";
    }
    page += "| | Ported | Quiet | Unported | In Champions | Not in Champions |\n\
             |---|---|---|---|---|---|\n";
    for (label, count) in rows(counts) {
        let not = count
            .not_in_champions
            .map_or_else(|| "not counted".to_owned(), |not| not.to_string());
        let _ = writeln!(
            page,
            "| {label} | {} | {} | {} | {} | {not} |",
            count.ported,
            count.quiet,
            count.unported,
            count.total()
        );
    }
    page
}

/// The comment's rows, before and after, as `| label | before | after |` lines.
#[must_use]
pub fn comparison(
    now: &BTreeMap<String, PortedCounts>,
    before: &BTreeMap<String, PortedCounts>,
) -> String {
    let earlier = rows(before);
    let mut out = String::new();
    for (at, (label, count)) in rows(now).into_iter().enumerate() {
        let then = if before.is_empty() {
            "not measured".to_owned()
        } else {
            earlier[at].1.to_string()
        };
        let _ = writeln!(out, "| {label} | {then} | {count} |");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exclusion(kind: ExclusionKind, effects: &[&str]) -> Exclusion {
        Exclusion {
            kind,
            reason: "x".to_owned(),
            needs: Vec::new(),
            effects: effects.iter().map(|&e| e.to_owned()).collect(),
            blocks: Vec::new(),
            outcomes: Vec::new(),
        }
    }

    #[test]
    fn every_effect_with_code_is_counted_once_under_its_kind() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let excluded = parity_files::exclusions(&parity_files::Repo::at(&root)).unwrap();
        let counts = now(&excluded);
        let listed = ps_engine::effects_with_code().count();
        let counted = |c: &PortedCounts| c.total() + c.not_in_champions.unwrap();
        assert_eq!(counts.values().map(counted).sum::<usize>(), listed);
        let kinds: Vec<_> = KINDS.iter().map(|(kind, _)| (*kind).to_owned()).collect();
        assert!(counts.keys().all(|kind| kinds.contains(kind)), "{counts:?}");
        assert!(counts["ability"].ported > 0 && counts["ability"].quiet > 0);
        assert!(counts["ability"].not_in_champions > Some(0));
    }

    #[test]
    fn only_an_effect_left_out_for_now_is_counted_as_in_champions() {
        let effects = [
            ("move:pound", Porting::Unported),
            ("move:spore", Porting::Unported),
            ("ability:teravolt", Porting::Ported),
            ("ability:intimidate", Porting::Ported),
            ("item:leftovers", Porting::Quiet),
        ];
        let excluded = [
            exclusion(ExclusionKind::LeftOut, &["move:pound"]),
            exclusion(
                ExclusionKind::NotInChampions,
                &["move:spore", "ability:teravolt"],
            ),
            // Neither in Showdown's code nor counted.
            exclusion(ExclusionKind::NotInChampions, &["move:nothing"]),
        ];
        let counts = count(effects, &excluded);
        let counted = |ported, quiet, unported, not| PortedCounts {
            ported,
            quiet,
            unported,
            not_in_champions: Some(not),
        };
        // Pound is a gap; Spore isn't, nor is Teravolt, though the engine has it.
        assert_eq!(counts["move"], counted(0, 0, 1, 1));
        assert_eq!(counts["ability"], counted(1, 0, 0, 1));
        assert_eq!(counts["item"], counted(0, 1, 0, 0));
        let page = to_markdown(&counts);
        assert!(
            page.contains("| Effects with code | 1 | 1 | 1 | 3 | 2 |"),
            "{page}"
        );
        assert!(page.contains("| &emsp;Conditions | 0 | 0 | 0 | 0 | 0 |"));
    }

    #[test]
    fn the_page_and_the_comment_show_each_kind() {
        let counts = BTreeMap::from([(
            "item".to_owned(),
            PortedCounts {
                ported: 2,
                quiet: 1,
                unported: 7,
                not_in_champions: Some(4),
            },
        )]);
        let page = to_markdown(&counts);
        assert!(
            page.contains("| | Ported | Quiet | Unported | In Champions | Not in Champions |"),
            "{page}"
        );
        assert!(page.contains("| Effects with code | 2 | 1 | 7 | 10 | 4 |"));
        assert!(page.contains("| &emsp;Items | 2 | 1 | 7 | 10 | 4 |"));
        assert!(page.contains("| &emsp;Moves | 0 | 0 | 0 | 0 | 0 |"));
        assert!(to_markdown(&BTreeMap::new()).contains("Not counted."));
        let comment = comparison(&counts, &BTreeMap::new());
        let after = "2 ported, 1 quiet, of 10 in Champions (4 more not in Champions)";
        assert!(comment.contains(&format!("| &emsp;Items | not measured | {after} |")));
        let comment = comparison(&counts, &counts);
        assert!(comment.contains(&format!("| {after} | {after} |")));
    }

    #[test]
    fn counts_from_before_the_split_by_champions_show_as_they_were() {
        // As `status.json` kept them before `not_in_champions`.
        let old: BTreeMap<String, PortedCounts> =
            serde_json::from_str(r#"{"item": {"ported": 2, "quiet": 1, "unported": 7}}"#).unwrap();
        assert_eq!(old["item"].not_in_champions, None);
        let now = BTreeMap::from([(
            "item".to_owned(),
            PortedCounts {
                ported: 3,
                quiet: 1,
                unported: 2,
                not_in_champions: Some(4),
            },
        )]);
        let comment = comparison(&now, &old);
        assert!(
            comment.contains(
                "| &emsp;Items | 2 ported, 1 quiet, of 10 | \
                 3 ported, 1 quiet, of 6 in Champions (4 more not in Champions) |"
            ),
            "{comment}"
        );
        assert!(comment.contains("| &emsp;Moves | 0 ported, 0 quiet, of 0 | "));
        assert!(to_markdown(&old).contains("| &emsp;Items | 2 | 1 | 7 | 10 | not counted |"));
        // Written again, the new field is kept.
        let written = serde_json::to_string(&now).unwrap();
        assert!(written.contains("\"not_in_champions\":4"), "{written}");
    }
}
