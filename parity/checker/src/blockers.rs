//! What stops the most scenarios: each `unported: …` reason in `parity/status.json`, with how
//! many scenarios stop at it, most first. It shows which one thing would let the most
//! scenarios go further, for the status page and the comment on a pull request.
//!
//! It's worked out from each scenario's verdict, so `status.json` doesn't store it, and one
//! written before it was counted reads the same. Mismatches aren't counted: each goes wrong
//! somewhere different.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::verdict::Kind;

/// How many rows of the ranking the comment shows. The status page has them all.
const IN_THE_COMMENT: usize = 10;

/// Each reason scenarios stop at, with how many, most first, then by name.
#[must_use]
pub fn ranking(scenarios: &BTreeMap<String, String>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for headline in scenarios.values() {
        if matches!(Kind::read(headline), Some((Kind::Unported, _))) {
            *counts.entry(headline).or_default() += 1;
        }
    }
    let mut ranked: Vec<_> = counts
        .into_iter()
        .map(|(reason, count)| (reason.to_owned(), count))
        .collect();
    ranked.sort_by_key(|(reason, count)| (std::cmp::Reverse(*count), reason.clone()));
    ranked
}

/// The status page's section, with every reason.
#[must_use]
pub fn to_markdown(scenarios: &BTreeMap<String, String>) -> String {
    let ranked = ranking(scenarios);
    if ranked.is_empty() {
        return String::new();
    }
    let mut page = "\n## What stopped the scenarios\n\n| | Scenarios |\n|---|---|\n".to_owned();
    for (reason, count) in ranked {
        let _ = writeln!(page, "| {reason} | {count} |");
    }
    page
}

/// The comment's section: the reasons that stop the most scenarios now, with how many each
/// stopped before.
#[must_use]
pub fn comparison(now: &BTreeMap<String, String>, before: &BTreeMap<String, String>) -> String {
    let ranked = ranking(now);
    if ranked.is_empty() {
        return String::new();
    }
    let then: BTreeMap<_, _> = ranking(before).into_iter().collect();
    let mut out =
        "\n#### What stops the most scenarios\n\n| | Before | After |\n|---|---|---|\n".to_owned();
    for (reason, count) in ranked.iter().take(IN_THE_COMMENT) {
        let _ = writeln!(
            out,
            "| {reason} | {} | {count} |",
            then.get(reason).copied().unwrap_or(0)
        );
    }
    if ranked.len() > IN_THE_COMMENT {
        let _ = writeln!(
            out,
            "\n{} more in `parity/status.md`.",
            ranked.len() - IN_THE_COMMENT
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenarios(verdicts: &[&str]) -> BTreeMap<String, String> {
        let named = verdicts.iter().enumerate();
        named
            .map(|(at, v)| (format!("turn/{at:02}"), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn unported_reasons_are_ranked_most_first() {
        let now = scenarios(&[
            "unported: move: Protect",
            "match",
            "unported: item: Leftovers",
            "mismatch: step 2, log 4",
            "unported: move: Protect",
        ]);
        assert_eq!(
            ranking(&now),
            [
                ("unported: move: Protect".to_owned(), 2),
                ("unported: item: Leftovers".to_owned(), 1),
            ]
        );
        let page = to_markdown(&now);
        assert!(
            page.contains("| unported: move: Protect | 2 |\n| unported: item: Leftovers | 1 |")
        );
        let before = scenarios(&["unported: move: Protect"]);
        let comment = comparison(&now, &before);
        assert!(
            comment.contains("| unported: move: Protect | 1 | 2 |"),
            "{comment}"
        );
        assert!(comment.contains("| unported: item: Leftovers | 0 | 1 |"));
        assert!(!comment.contains("more in"));
        assert!(comparison(&scenarios(&["match"]), &before).is_empty());
    }

    #[test]
    fn the_comment_shows_only_the_top_ten() {
        let reasons: Vec<_> = (0..12).map(|n| format!("unported: move: {n}")).collect();
        let now = scenarios(&reasons.iter().map(String::as_str).collect::<Vec<_>>());
        let comment = comparison(&now, &BTreeMap::new());
        assert_eq!(comment.matches("| 0 | 1 |").count(), 10);
        assert!(comment.contains("2 more in `parity/status.md`."));
    }
}
