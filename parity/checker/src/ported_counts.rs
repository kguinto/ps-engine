//! How many of the effects that Showdown has code for the engine has ported, by kind, for
//! the status page and the comment on a pull request.
//!
//! The engine says how far it has each one (`ps_engine::effects_with_code`): ported, quiet
//! (nothing to do yet in the battles it can play) or unported. `parity/status.json` keeps
//! the counts, so a pull request's comment can compare them with its base. A status from
//! before they were counted has none, and the comment says they weren't measured.

use std::collections::BTreeMap;
use std::fmt::Write;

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
/// that needs saying: the other two are what they sound like.
pub const EXPLANATION: &str = "Of the effects that Showdown has code for: **Ported:** the \
    engine does it. **Unported:** a battle that reaches it stops with an error. **Quiet:** \
    Showdown has code for it, but that code can't do anything yet in the battles the engine \
    plays, so a battle carries on. Each quiet effect is listed with its reason in `QUIET` in \
    `crates/ps-engine/src/effects.rs`, and is ported or checked again as the engine plays more.";

/// How many effects of a kind are ported, quiet and unported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortedCounts {
    /// The engine does what they do.
    pub ported: usize,
    /// They need nothing yet.
    pub quiet: usize,
    /// A battle that reaches one stops.
    pub unported: usize,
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
        Self {
            ported: self.ported + other.ported,
            quiet: self.quiet + other.quiet,
            unported: self.unported + other.unported,
        }
    }

    /// How many there are.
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
        )
    }
}

/// How many of each kind the engine has ported now, by kind.
#[must_use]
pub fn now() -> BTreeMap<String, PortedCounts> {
    let mut counts = BTreeMap::new();
    for (effect, porting) in ps_engine::effects_with_code() {
        let kind = effect.split_once(':').map_or(effect, |(kind, _)| kind);
        counts
            .entry(kind.to_owned())
            .or_insert_with(PortedCounts::default)
            .add(porting);
    }
    counts
}

/// A row for all effects, then one for each kind.
fn rows(counts: &BTreeMap<String, PortedCounts>) -> Vec<(String, PortedCounts)> {
    let of = |kind: &str| counts.get(kind).copied().unwrap_or_default();
    let all = counts
        .values()
        .fold(PortedCounts::default(), |a, b| a.plus(*b));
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
    page += "| | Ported | Quiet | Unported | Of |\n|---|---|---|---|---|\n";
    for (label, count) in rows(counts) {
        let _ = writeln!(
            page,
            "| {label} | {} | {} | {} | {} |",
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

    #[test]
    fn every_effect_with_code_is_counted_once_under_its_kind() {
        let counts = now();
        let listed = ps_engine::effects_with_code().count();
        assert_eq!(counts.values().map(|c| c.total()).sum::<usize>(), listed);
        let kinds: Vec<_> = KINDS.iter().map(|(kind, _)| (*kind).to_owned()).collect();
        assert!(counts.keys().all(|kind| kinds.contains(kind)), "{counts:?}");
        assert!(counts["ability"].ported > 0 && counts["ability"].quiet > 0);
    }

    #[test]
    fn the_page_and_the_comment_show_each_kind() {
        let counts = BTreeMap::from([(
            "item".to_owned(),
            PortedCounts {
                ported: 2,
                quiet: 1,
                unported: 7,
            },
        )]);
        let page = to_markdown(&counts);
        assert!(
            page.contains("| Effects with code | 2 | 1 | 7 | 10 |"),
            "{page}"
        );
        assert!(page.contains("| &emsp;Items | 2 | 1 | 7 | 10 |"));
        assert!(page.contains("| &emsp;Moves | 0 | 0 | 0 | 0 |"));
        assert!(to_markdown(&BTreeMap::new()).contains("Not counted."));
        let comment = comparison(&counts, &BTreeMap::new());
        assert!(comment.contains("| &emsp;Items | not measured | 2 ported, 1 quiet, of 10 |"));
        let comment = comparison(&counts, &counts);
        assert!(comment.contains("| 2 ported, 1 quiet, of 10 | 2 ported, 1 quiet, of 10 |"));
    }
}
