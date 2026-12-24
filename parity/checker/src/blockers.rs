//! What stops the most scenarios: each `unported: …` reason in `status.json`, with how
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

/// The comment's section: the reasons that stop the most scenarios now, and those that
/// stopped the most before, with how many each stops before and after. So a change that
/// clears one of the top reasons shows it going to 0.
#[must_use]
pub fn comparison(now: &BTreeMap<String, String>, before: &BTreeMap<String, String>) -> String {
    let (ranked, earlier) = (ranking(now), ranking(before));
    let top = |ranked: &[(String, usize)]| -> Vec<String> {
        ranked
            .iter()
            .take(IN_THE_COMMENT)
            .map(|(r, _)| r.clone())
            .collect()
    };
    let mut shown = top(&ranked);
    for reason in top(&earlier) {
        if !shown.contains(&reason) {
            shown.push(reason);
        }
    }
    if shown.is_empty() {
        return String::new();
    }
    let (after, then): (BTreeMap<_, _>, BTreeMap<_, _>) = (
        ranked.iter().cloned().collect(),
        earlier.into_iter().collect(),
    );
    let count = |counts: &BTreeMap<String, usize>, reason: &String| {
        counts.get(reason).copied().unwrap_or(0)
    };
    shown.sort_by_key(|reason| {
        let key = (count(&after, reason), count(&then, reason));
        (std::cmp::Reverse(key), reason.clone())
    });
    let mut out =
        "\n#### What stops the most scenarios\n\n| | Before | After |\n|---|---|---|\n".to_owned();
    for reason in &shown {
        let _ = writeln!(
            out,
            "| {reason} | {} | {} |",
            count(&then, reason),
            count(&after, reason)
        );
    }
    let more = ranked.iter().filter(|(r, _)| !shown.contains(r)).count();
    if more > 0 {
        let _ = writeln!(
            out,
            "\n{more} more in `status.md`, in this CI run's `parity-status-<commit>` artifact."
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
        // One that no longer stops anything shows going to 0.
        let cleared = comparison(&scenarios(&["match"]), &before);
        assert!(
            cleared.contains("| unported: move: Protect | 1 | 0 |"),
            "{cleared}"
        );
        assert!(comparison(&scenarios(&["match"]), &BTreeMap::new()).is_empty());
    }

    #[test]
    fn the_comment_shows_only_the_top_ten() {
        let reasons: Vec<_> = (0..12).map(|n| format!("unported: move: {n}")).collect();
        let now = scenarios(&reasons.iter().map(String::as_str).collect::<Vec<_>>());
        let comment = comparison(&now, &BTreeMap::new());
        assert_eq!(comment.matches("| 0 | 1 |").count(), 10);
        assert!(comment.contains("2 more in `status.md`, in this CI run's"));
    }
}
