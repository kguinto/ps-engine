//! What the nightly random battles tell GitHub: a new issue, a comment on an open one, or
//! nothing, with its text, from the `report.json` that
//! [`explore_report`](crate::explore_report) wrote and the nightly issues that are open.
//! `.github/workflows/nightly-random-battles.yml` runs it, then posts what it wrote with
//! `gh`, in a job that can write issues and runs none of the repo's code.
//!
//! Three things are worth telling: groups of battles that differ from Showdown, battles the
//! harness couldn't record, and battles that couldn't be checked. Unported reasons aren't:
//! they're work not done yet rather than something wrong, and the run's summary lists them.
//! A night with none of the three tells nothing.
//!
//! Each of those is an entry with a key, written in the text as inline code: a group's key
//! without its kind, `couldn't be recorded`, or `couldn't be checked: ` and the reason's
//! first line without its digits, as [`first_difference`](crate::first_difference) does for
//! a failure. An entry whose key is in the body of an open nightly issue is a repeat, and
//! links to the newest such issue. If every entry is a repeat, it's a comment on the newest
//! open nightly issue; otherwise a new issue, which lists the repeats too. Each entry lists
//! its battles either way, since two bugs can share a key.
//!
//! Battles not recorded or not checked are grouped the same way, so that a harness failure
//! that lasts for weeks makes one issue with a comment a night, not an issue a night. Their
//! numbers are never repeats, since no two nights play the same battle, so grouping is the
//! only way they can be.
//!
//! The text is data from battles and errors, so it's only ever in code spans and code
//! blocks, which GitHub doesn't turn into mentions or links to issues. The title has only
//! the date and counts. The body is kept under GitHub's limit of 65,536 characters: long
//! details and lists of numbers are cut, and entries that don't fit are left out, with a
//! note. An entry left out isn't in the issue, so it counts as new the next night it's
//! seen.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::Deserialize;

use crate::explore_report::{Group, NotChecked, Report};
use crate::first_difference::without_digits;
use crate::verdict::Kind;

/// The most a body can be, in bytes, which are never fewer than GitHub's characters. It
/// leaves room under GitHub's 65,536 for the note on what was left out.
const MOST: usize = 60_000;

/// The most of an example's verdict shown, in bytes.
const MOST_DETAIL: usize = 2_000;

/// The most battle numbers listed for one entry.
const MOST_NUMBERS: usize = 100;

/// An open nightly issue, as `gh issue list --json number,body` gives it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct OpenIssue {
    /// Its number.
    pub number: u64,
    /// Its text.
    #[serde(default)]
    pub body: String,
}

/// The run that played the battles, for its links and the date in the title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The day it ran, such as `31 Dec`.
    day: String,
    /// Its page on GitHub.
    url: String,
    /// The commit it played.
    commit: String,
    /// The commit's page on GitHub.
    commit_url: String,
}

impl Run {
    /// Checks a run's details: the date as `2026-12-31`, the repo's address such as
    /// `https://github.com/kguinto/ps-engine`, the run's id and the commit's hash.
    ///
    /// # Errors
    ///
    /// If one isn't in that form.
    pub fn new(date: &str, repo: &str, id: &str, commit: &str) -> Result<Self, String> {
        let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let day = match date.split('-').collect::<Vec<_>>()[..] {
            [year, month, day] if digits(year) && digits(month) && digits(day) => {
                let day = day
                    .parse::<u8>()
                    .ok()
                    .filter(|d| (1..=31).contains(d))
                    .ok_or_else(|| format!("not a date such as 2026-12-31: {date}"))?;
                let month = month
                    .parse::<usize>()
                    .ok()
                    .and_then(|m| m.checked_sub(1))
                    .and_then(|m| MONTHS.get(m))
                    .ok_or_else(|| format!("not a date such as 2026-12-31: {date}"))?;
                format!("{day} {month}")
            }
            _ => return Err(format!("not a date such as 2026-12-31: {date}")),
        };
        let safe = |c: char| c.is_ascii_alphanumeric() || "-._/:".contains(c);
        if !repo.starts_with("https://") || !repo.chars().all(safe) {
            return Err(format!("not a repo's address: {repo}"));
        }
        if !digits(id) {
            return Err(format!("not a run's id: {id}"));
        }
        if commit.len() < 7 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("not a commit's hash: {commit}"));
        }
        let repo = repo.trim_end_matches('/');
        Ok(Self {
            day,
            url: format!("{repo}/actions/runs/{id}"),
            commit: commit.to_owned(),
            commit_url: format!("{repo}/commit/{commit}"),
        })
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// What to tell GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing: every battle matched or stopped at something unported.
    Nothing,
    /// Open an issue.
    Open {
        /// Its title.
        title: String,
        /// Its body, in markdown.
        body: String,
    },
    /// Comment on an open issue, since all it found is in open issues already.
    Comment {
        /// The issue's number.
        issue: u64,
        /// The comment, in markdown.
        body: String,
    },
}

impl Action {
    /// The step outputs for GitHub Actions: `action=` `none`, `open` or `comment`, and for
    /// a comment, `issue=` its number.
    #[must_use]
    pub fn outputs(&self) -> String {
        match self {
            Self::Nothing => "action=none\n".to_owned(),
            Self::Open { .. } => "action=open\n".to_owned(),
            Self::Comment { issue, .. } => format!("action=comment\nissue={issue}\n"),
        }
    }
}

/// Decides what to tell GitHub about a night's report, given the nightly issues that are
/// open.
#[must_use]
pub fn decide(report: &Report, open: &[OpenIssue], run: &Run) -> Action {
    let entries: Vec<Entry<'_>> = entries(report)
        .into_iter()
        .map(|(key, battles)| {
            let marker = code(&key);
            let seen_in = open
                .iter()
                .filter(|issue| issue.body.contains(&marker))
                .map(|issue| issue.number)
                .max();
            Entry {
                key,
                battles,
                seen_in,
            }
        })
        .collect();
    if entries.is_empty() {
        return Action::Nothing;
    }
    let totals = totals(report);
    let newest = open.iter().map(|issue| issue.number).max();
    match newest {
        Some(issue) if entries.iter().all(|e| e.seen_in.is_some()) => {
            let head = format!(
                "Seen again by {} of {}, battles {} to {} on {}: {}. All of it is in \
                 open nightly issues already, so this is a comment rather than a new issue.\n",
                link("the nightly random battles", &run.url),
                run.day,
                thousands(&report.first),
                thousands(&report.last),
                commit_link(run),
                totals,
            );
            Action::Comment {
                issue,
                body: body(&head, &entries, run),
            }
        }
        _ => {
            let repeats = entries.iter().filter(|e| e.seen_in.is_some()).count();
            let mut head = format!(
                "{} played battles {} to {} on {}: {}.",
                link("The nightly random battles", &run.url),
                thousands(&report.first),
                thousands(&report.last),
                commit_link(run),
                totals,
            );
            let unported: usize = report
                .groups
                .iter()
                .filter(|g| kind(g) == Kind::Unported)
                .map(|g| g.count)
                .sum();
            if unported > 0 {
                let _ = write!(
                    head,
                    " {} more stop at something unported, which the run's summary lists.",
                    battles(unported)
                );
            }
            if repeats > 0 {
                let _ = write!(
                    head,
                    " {} of the {} below {} in an open nightly issue already, as {} says; \
                     {} listed here too, since two bugs can look the same.",
                    repeats,
                    entries.len(),
                    if repeats == 1 { "is" } else { "are" },
                    if repeats == 1 { "it" } else { "each" },
                    if repeats == 1 { "it's" } else { "they're" },
                );
            }
            head.push('\n');
            Action::Open {
                title: format!("Nightly random battles, {}: {totals}", run.day),
                body: body(&head, &entries, run),
            }
        }
    }
}

/// Something worth telling, with the key that finds it in an issue.
struct Entry<'a> {
    key: String,
    battles: Battles<'a>,
    /// The newest open nightly issue it's in.
    seen_in: Option<u64>,
}

enum Battles<'a> {
    Differ(&'a Group),
    NotRecorded(&'a [u32]),
    NotChecked(Vec<&'a NotChecked>),
}

impl Battles<'_> {
    fn count(&self) -> usize {
        match self {
            Self::Differ(group) => group.count,
            Self::NotRecorded(numbers) => numbers.len(),
            Self::NotChecked(battles) => battles.len(),
        }
    }
}

/// The report's entries, with their keys: groups that differ, in the report's order, then
/// the battles not recorded, then those not checked, grouped by reason.
fn entries(report: &Report) -> Vec<(String, Battles<'_>)> {
    let mut entries: Vec<(String, Battles<'_>)> = report
        .groups
        .iter()
        .filter(|g| kind(g) == Kind::Mismatch)
        .map(|g| {
            let key = Kind::read(&g.key).map_or(g.key.as_str(), |(_, rest)| rest);
            (key.to_owned(), Battles::Differ(g))
        })
        .collect();
    if !report.not_recorded.is_empty() {
        entries.push((
            "couldn't be recorded".to_owned(),
            Battles::NotRecorded(&report.not_recorded),
        ));
    }
    let mut by_reason: BTreeMap<String, Vec<&NotChecked>> = BTreeMap::new();
    for battle in &report.not_checked {
        let first = battle.reason.lines().next().unwrap_or_default();
        let key = format!("couldn't be checked: {}", without_digits(&one_line(first)));
        by_reason.entry(key).or_default().push(battle);
    }
    entries.extend(
        by_reason
            .into_iter()
            .map(|(key, battles)| (key, Battles::NotChecked(battles))),
    );
    entries
}

/// The kind of a group, as the report sorts it.
fn kind(group: &Group) -> Kind {
    Kind::read(&group.key).map_or(Kind::Mismatch, |(kind, _)| kind)
}

/// What was found, in words: `17 of 16,000 differ`, then how many couldn't be recorded or
/// checked, out of all the numbers the run meant to play.
fn totals(report: &Report) -> String {
    let differ: usize = report
        .groups
        .iter()
        .filter(|g| kind(g) == Kind::Mismatch)
        .map(|g| g.count)
        .sum();
    let parts: Vec<(usize, &str)> = [
        (differ, "differ"),
        (report.not_recorded.len(), "couldn't be recorded"),
        (report.not_checked.len(), "couldn't be checked"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .collect();
    let all = (u64::from(report.last) + 1).saturating_sub(u64::from(report.first));
    let words: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, (count, what))| {
            if i == 0 {
                format!("{} of {} {what}", thousands(count), thousands(&all))
            } else {
                format!("{} {what}", thousands(count))
            }
        })
        .collect();
    match &words[..] {
        [] => "nothing to report".to_owned(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The text of an issue or comment: `head`, the entries that fit, and links to the run.
fn body(head: &str, entries: &[Entry<'_>], run: &Run) -> String {
    let foot = format!(
        "\n---\n\n{} · {} · the artifact has the battle files of the examples and of any \
         battle not checked, for `cargo xtask parity keep <number> <scenario>`.\n",
        link("The run", &run.url),
        commit_link(run),
    );
    let mut text = head.to_owned();
    let mut section = "";
    let mut shown = 0;
    for entry in entries {
        let heading = match entry.battles {
            Battles::Differ(_) => "\n## Differences from Showdown\n",
            _ => "\n## Battles that couldn't be recorded or checked\n",
        };
        let mut part = String::new();
        if heading != section {
            part.push_str(heading);
        }
        part.push_str(&entry_text(entry));
        if text.len() + part.len() + foot.len() > MOST {
            break;
        }
        text.push_str(&part);
        section = heading;
        shown += 1;
    }
    if shown < entries.len() {
        let left = entries.len() - shown;
        let _ = writeln!(
            text,
            "\n{} more {} left out, to keep under GitHub's limit on an issue's length: the \
             run's summary has them all.",
            left,
            if left == 1 { "entry is" } else { "entries are" },
        );
    }
    text.push_str(&foot);
    text
}

/// One entry: a heading with its count and key, then where it's been seen and its battles.
fn entry_text(entry: &Entry<'_>) -> String {
    let mut text = format!(
        "\n### {}: {}\n\n",
        battles(entry.battles.count()),
        code(&entry.key)
    );
    if let Some(issue) = entry.seen_in {
        let _ = writeln!(text, "Already in #{issue}.\n");
    }
    match &entry.battles {
        Battles::Differ(group) => {
            let example = &group.example;
            let place = match example.step {
                Some(step) => format!("first differs at step {step} of its {}", example.steps),
                None => "goes wrong outside any step".to_owned(),
            };
            let mut verdict = example.headline.clone();
            if let Some(detail) = &example.detail {
                verdict.push('\n');
                verdict.push_str(detail);
            }
            let _ = write!(
                text,
                "The smallest example, battle {}, with seed {}, {place}:\n\n{}\nTo play it again: {}\n",
                example.number,
                code(&example.seed),
                block(&cut(&verdict, MOST_DETAIL)),
                replay(example.number),
            );
        }
        Battles::NotRecorded(numbers) => {
            let _ = write!(
                text,
                "The harness failed on these, so the error is in the run's log: {}.\n\nTo try \
                 one again: {}\n",
                numbers_list(numbers),
                replay(numbers[0]),
            );
        }
        Battles::NotChecked(battles) => {
            for battle in battles.iter().take(MOST_NUMBERS) {
                let _ = writeln!(
                    text,
                    "- battle {}: {}; to play it again: {}",
                    battle.number,
                    code(&cut(&one_line(&battle.reason), MOST_DETAIL)),
                    replay(battle.number),
                );
            }
            if battles.len() > MOST_NUMBERS {
                let _ = writeln!(
                    text,
                    "- and {} more, in the run's summary",
                    battles.len() - MOST_NUMBERS
                );
            }
        }
    }
    text
}

/// Battle numbers as a list, with no more than [`MOST_NUMBERS`] of them.
fn numbers_list(numbers: &[u32]) -> String {
    let shown: Vec<String> = numbers
        .iter()
        .take(MOST_NUMBERS)
        .map(u32::to_string)
        .collect();
    let mut list = shown.join(", ");
    if numbers.len() > MOST_NUMBERS {
        let _ = write!(
            list,
            " and {} more, in the run's summary",
            numbers.len() - MOST_NUMBERS
        );
    }
    list
}

/// The command that plays one battle again.
fn replay(number: u32) -> String {
    format!("`cargo xtask parity explore 1 --from {number}`")
}

/// A number of battles, in words: `1 battle` or `2,000 battles`.
fn battles(count: usize) -> String {
    if count == 1 {
        "1 battle".to_owned()
    } else {
        format!("{} battles", thousands(&count))
    }
}

/// A whole number with commas between thousands: `16,000`.
fn thousands(number: &dyn std::fmt::Display) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A markdown link. The text and address are the module's own, never a battle's.
fn link(text: &str, url: &str) -> String {
    format!("[{text}]({url})")
}

/// The run's commit, short, linked to its page.
fn commit_link(run: &Run) -> String {
    format!("commit [`{}`]({})", &run.commit[..7], run.commit_url)
}

/// Text on one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text cut to at most `most` bytes, on a character's boundary, saying so if it's cut.
fn cut(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} [cut: the run's summary has the rest]", &text[..end])
}

/// The longest run of backticks in some text.
fn longest_backticks(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

/// Text on one line as inline code, with more backticks around it than any run inside, so
/// that nothing in it ends the span early.
fn code(text: &str) -> String {
    let text = one_line(text);
    let ticks = "`".repeat(longest_backticks(&text) + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{ticks} {text} {ticks}")
    } else {
        format!("{ticks}{text}{ticks}")
    }
}

/// Text as a code block, fenced with more backticks than any run inside.
fn block(text: &str) -> String {
    let fence = "`".repeat(longest_backticks(text).max(2) + 1);
    format!("{fence}text\n{}\n{fence}\n", text.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore_report::Example;

    fn run() -> Run {
        Run::new(
            "2026-12-31",
            "https://github.com/kguinto/ps-engine",
            "12345",
            "0123456789abcdef0123456789abcdef01234567",
        )
        .unwrap()
    }

    fn group(key: &str, count: usize, number: u32) -> Group {
        Group {
            key: key.to_owned(),
            count,
            example: Example {
                number,
                seed: format!("sodium,{number:032x}"),
                step: Some(5),
                steps: 16,
                headline: format!("{}: step 5, log 2", key.split(':').next().unwrap()),
                detail: Some("    showdown: |-crit|p2a: Arcanine\n    engine:   |-damage|p2a: Arcanine|50/100".to_owned()),
            },
        }
    }

    fn report(groups: Vec<Group>, not_recorded: Vec<u32>, not_checked: Vec<NotChecked>) -> Report {
        Report {
            first: 2_000_001,
            last: 2_016_000,
            played: 16_000 - not_recorded.len(),
            matched: 15_980,
            not_recorded,
            not_checked,
            groups,
        }
    }

    fn differing() -> Report {
        report(
            vec![
                group("mismatch: ties t*:end:effect-order", 15, 2_010_938),
                group(
                    "mismatch: log: showdown |-crit|<pokemon> / engine |-damage|<pokemon>|<n>",
                    2,
                    2_000_500,
                ),
                group("unported: move:batonpass", 4, 2_000_007),
            ],
            vec![],
            vec![],
        )
    }

    fn issue(number: u64, body: &str) -> OpenIssue {
        OpenIssue {
            number,
            body: body.to_owned(),
        }
    }

    #[test]
    fn a_clean_night_tells_nothing() {
        assert_eq!(
            decide(&report(vec![], vec![], vec![]), &[], &run()),
            Action::Nothing
        );
        // Unported reasons alone aren't worth an issue.
        let unported = report(
            vec![group("unported: move:batonpass", 3, 2_000_002)],
            vec![],
            vec![],
        );
        assert_eq!(decide(&unported, &[issue(7, "")], &run()), Action::Nothing);
        assert_eq!(Action::Nothing.outputs(), "action=none\n");
    }

    #[test]
    fn differences_open_an_issue_with_each_group() {
        let Action::Open { title, body } = decide(&differing(), &[], &run()) else {
            panic!("no issue")
        };
        assert_eq!(title, "Nightly random battles, 31 Dec: 17 of 16,000 differ");
        assert!(body.starts_with(
            "[The nightly random battles](https://github.com/kguinto/ps-engine/actions/runs/12345) \
             played battles 2,000,001 to 2,016,000 on commit \
             [`0123456`](https://github.com/kguinto/ps-engine/commit/0123456789abcdef0123456789abcdef01234567): \
             17 of 16,000 differ. 4 battles more stop at something unported"
        ), "{body}");
        assert!(
            body.contains(
                "\n## Differences from Showdown\n\n### 15 battles: `ties t*:end:effect-order`\n\n\
             The smallest example, battle 2010938, with seed `sodium,000000000000000000000000001eaf3a`, \
             first differs at step 5 of its 16:\n\n```text\nmismatch: step 5, log 2\n    \
             showdown: |-crit|p2a: Arcanine\n"
            ),
            "{body}"
        );
        assert!(body.contains("To play it again: `cargo xtask parity explore 1 --from 2010938`\n"));
        assert!(!body.contains("batonpass"));
        assert!(!body.contains("Already in"));
        assert!(body.ends_with("for `cargo xtask parity keep <number> <scenario>`.\n"));
    }

    #[test]
    fn a_group_already_open_links_to_the_newest_issue_with_it() {
        let open = [
            issue(40, "### 3 battles: `ties t*:end:effect-order`"),
            issue(52, "### 9 battles: `ties t*:end:effect-order`"),
            issue(60, "something else, with `ties` in it"),
        ];
        let Action::Open { body, .. } = decide(&differing(), &open, &run()) else {
            panic!("no issue")
        };
        assert!(
            body.contains(
                "### 15 battles: `ties t*:end:effect-order`\n\nAlready in #52.\n\nThe smallest example, \
             battle 2010938"
            ),
            "{body}"
        );
        assert!(body.contains("1 of the 2 below is in an open nightly issue already"));
        // The new group says nothing about where it's been.
        let crit = body.find("|-crit|<pokemon>").unwrap();
        assert!(!body[crit..].contains("Already in"));
    }

    #[test]
    fn a_night_of_repeats_comments_on_the_newest_open_issue() {
        let open = [
            issue(40, "`ties t*:end:effect-order`"),
            issue(
                52,
                "`log: showdown |-crit|<pokemon> / engine |-damage|<pokemon>|<n>`",
            ),
            issue(61, "nothing"),
        ];
        let action = decide(&differing(), &open, &run());
        assert_eq!(action.outputs(), "action=comment\nissue=61\n");
        let Action::Comment { body, .. } = action else {
            panic!("no comment")
        };
        assert!(body.starts_with(
            "Seen again by [the nightly random battles](https://github.com/kguinto/ps-engine/actions/runs/12345) \
             of 31 Dec, battles 2,000,001 to 2,016,000 on commit"
        ), "{body}");
        assert!(body.contains("Already in #40."));
        assert!(body.contains("Already in #52."));
        // Each example is still listed, since two bugs can share a key.
        assert!(body.contains("battle 2010938") && body.contains("battle 2000500"));
    }

    #[test]
    fn battles_not_recorded_or_checked_are_entries_too() {
        let not_checked = vec![
            NotChecked {
                number: 2_000_004,
                reason: "not a position such as p1a: \"p2c\" at line 1 column 193708".to_owned(),
            },
            NotChecked {
                number: 2_000_009,
                reason: "not a position such as p2a: \"p1c\" at line 1 column 4".to_owned(),
            },
        ];
        let only = report(vec![], vec![2_000_003, 2_000_012], not_checked);
        let Action::Open { title, body } = decide(&only, &[], &run()) else {
            panic!("no issue")
        };
        assert_eq!(
            title,
            "Nightly random battles, 31 Dec: 2 of 16,000 couldn't be recorded and 2 couldn't \
             be checked"
        );
        assert!(
            body.contains(
                "## Battles that couldn't be recorded or checked\n\n### 2 battles: `couldn't be \
             recorded`\n\nThe harness failed on these, so the error is in the run's log: \
             2000003, 2000012.\n\nTo try one again: `cargo xtask parity explore 1 --from \
             2000003`\n"
            ),
            "{body}"
        );
        // Both reasons differ only in digits, so they're one entry.
        assert!(body.contains(
            "### 2 battles: `couldn't be checked: not a position such as p*a: \"p*c\" at line * \
             column *`\n\n- battle 2000004: `not a position such as p1a: \"p2c\" at line 1 column \
             193708`; to play it again: `cargo xtask parity explore 1 --from 2000004`\n"
        ), "{body}");
        assert!(!body.contains("## Differences"));

        // Seen before, they're a comment.
        let action = decide(&only, &[issue(70, &body)], &run());
        assert_eq!(action.outputs(), "action=comment\nissue=70\n");
    }

    #[test]
    fn the_title_lists_every_kind_found() {
        let mut all = differing();
        all.not_recorded = vec![2_000_100];
        all.not_checked = vec![NotChecked {
            number: 2_000_200,
            reason: "the check panicked".to_owned(),
        }];
        let Action::Open { title, .. } = decide(&all, &[], &run()) else {
            panic!("no issue")
        };
        assert_eq!(
            title,
            "Nightly random battles, 31 Dec: 17 of 16,000 differ, 1 couldn't be recorded and \
             1 couldn't be checked"
        );
    }

    #[test]
    fn battle_text_cant_mention_anyone_or_link_an_issue() {
        let mut odd = group(
            "mismatch: log: showdown |-message|@kguinto see #12 / engine |",
            1,
            2_000_001,
        );
        odd.example.detail = Some("    showdown: ``` @kguinto #12\n    engine:   `".to_owned());
        let not_checked = vec![NotChecked {
            number: 2_000_002,
            reason: "a `` tick @someone #3".to_owned(),
        }];
        let Action::Open { body, .. } =
            decide(&report(vec![odd], vec![], not_checked), &[], &run())
        else {
            panic!("no issue")
        };
        assert!(
            body.contains("### 1 battle: `log: showdown |-message|@kguinto see #12 / engine |`")
        );
        // The detail has three backticks in a row, so the fence has four.
        assert!(body.contains("````text\nmismatch: step 5, log 2\n    showdown: ``` @kguinto #12\n    engine:   `\n````\n"), "{body}");
        assert!(
            body.contains("- battle 2000002: ```a `` tick @someone #3```"),
            "{body}"
        );
        // Outside code, and headings' own marks, there's no `@` or `#`.
        let outside = outside_code(&body);
        assert!(
            !outside.contains('@') && !outside.contains('#'),
            "{outside}"
        );
    }

    /// The text of a body outside its code blocks and code spans, without headings' marks.
    fn outside_code(body: &str) -> String {
        let mut outside = String::new();
        let mut fence: Option<usize> = None;
        for line in body.lines() {
            let ticks = line.len() - line.trim_start_matches('`').len();
            if ticks >= 3 && fence.is_none_or(|f| f == ticks) {
                fence = if fence.is_some() { None } else { Some(ticks) };
                continue;
            }
            if fence.is_some() {
                continue;
            }
            let mut rest = line.trim_start_matches('#');
            while let Some(start) = rest.find('`') {
                outside.push_str(&rest[..start]);
                let run = rest[start..].len() - rest[start..].trim_start_matches('`').len();
                let after = &rest[start + run..];
                let closing = "`".repeat(run);
                let end = (0..after.len())
                    .find(|&i| {
                        after[i..].starts_with(&closing)
                            && !after[i + run..].starts_with('`')
                            && (i == 0 || !after[..i].ends_with('`'))
                    })
                    .expect("a code span ends");
                rest = &after[end + run..];
            }
            outside.push_str(rest);
            outside.push('\n');
        }
        outside
    }

    #[test]
    fn code_spans_and_blocks_hold_any_backticks() {
        assert_eq!(code("a b"), "`a b`");
        assert_eq!(code("a`b"), "``a`b``");
        assert_eq!(code("`a"), "`` `a ``");
        assert_eq!(code("a\n  b"), "`a b`");
        assert_eq!(block("x"), "```text\nx\n```\n");
        assert_eq!(block("````"), "`````text\n````\n`````\n");
    }

    #[test]
    fn a_long_body_is_cut_to_fit() {
        let mut groups: Vec<Group> = (0..2_000_u32)
            .map(|i| {
                group(
                    &format!(
                        "mismatch: state /path/number-{}",
                        "x".repeat((i % 50) as usize) + &i.to_string()
                    ),
                    1,
                    2_000_001 + i,
                )
            })
            .collect();
        groups[0].example.detail = Some("y".repeat(10_000));
        let Action::Open { body, .. } = decide(
            &report(groups, (2_000_001..2_010_000).collect(), vec![]),
            &[],
            &run(),
        ) else {
            panic!("no issue")
        };
        assert!(body.len() <= 65_536, "{}", body.len());
        assert!(body.contains("[cut: the run's summary has the rest]"));
        assert!(body.contains("more entries are left out, to keep under GitHub's limit"));
        assert!(body.ends_with("for `cargo xtask parity keep <number> <scenario>`.\n"));
    }

    #[test]
    fn a_long_list_of_numbers_is_cut() {
        let Action::Open { body, .. } =
            decide(&report(vec![], (1..=150).collect(), vec![]), &[], &run())
        else {
            panic!("no issue")
        };
        assert!(
            body.contains("99, 100 and 50 more, in the run's summary."),
            "{body}"
        );
    }

    #[test]
    fn runs_are_checked() {
        assert_eq!(run().day, "31 Dec");
        let repo = "https://github.com/kguinto/ps-engine";
        let commit = "0123456789abcdef";
        assert_eq!(
            Run::new("2027-01-01", repo, "1", commit).unwrap().day,
            "1 Jan"
        );
        assert!(Run::new("2027-13-01", repo, "1", commit).is_err());
        assert!(Run::new("31 Dec", repo, "1", commit).is_err());
        assert!(Run::new("2027-01-01", "http://x", "1", commit).is_err());
        assert!(Run::new("2027-01-01", "https://x/$(y)", "1", commit).is_err());
        assert!(Run::new("2027-01-01", repo, "1a", commit).is_err());
        assert!(Run::new("2027-01-01", repo, "1", "main").is_err());
    }

    #[test]
    fn numbers_have_commas() {
        assert_eq!(thousands(&7_u32), "7");
        assert_eq!(thousands(&16_000_u32), "16,000");
        assert_eq!(thousands(&2_016_000_u32), "2,016,000");
    }

    #[test]
    fn a_report_reads_back_from_its_json() {
        let report = differing();
        let read: Report = serde_json::from_str(&report.to_json()).unwrap();
        assert_eq!(read, report);
        let open: Vec<OpenIssue> =
            serde_json::from_str(r#"[{"number": 3, "body": "x", "title": "t"}]"#).unwrap();
        assert_eq!(open, [issue(3, "x")]);
    }
}
