//! The first page: what needs attention, with links onwards. For `main`, that's what differs
//! from Showdown and what stops the most battles. For a pull request, it's what the pull request changes.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::battles::table;
use super::{Contents, Entry, Main};
use crate::frame::{Page, Section, escape};

/// How many of each thing it lists before leaving the rest to the full list.
const MOST: usize = 20;

pub(super) fn page(contents: &Contents<'_>) -> String {
    let body = match contents.main {
        Some(main) => changes(contents, main),
        None => state(contents),
    };
    Page {
        title: "Parity with Showdown",
        section: Section::Overview,
        top: "",
        body: &body,
        style: "",
        script: "",
    }
    .html()
}

fn of_kind<'a>(battles: &'a [Entry], kind: &str) -> Vec<&'a Entry> {
    battles.iter().filter(|e| e.kind() == kind).collect()
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// A heading and a table of battles, or nothing if there are none.
fn section(contents: &Contents<'_>, title: &str, entries: &[&Entry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let shown = &entries[..entries.len().min(MOST)];
    let more = match entries.len() - shown.len() {
        0 => String::new(),
        n => {
            format!("<p class=\"mute\">And {n} more, in <a href=\"battles.html\">Battles</a>.</p>")
        }
    };
    format!("<h2>{title}</h2>{}{more}", table(contents, shown, ""))
}

/// Where things stand.
fn state(contents: &Contents<'_>) -> String {
    let differs = of_kind(contents.battles, "mismatch");
    let matches = of_kind(contents.battles, "match").len();
    let unported = of_kind(contents.battles, "unported").len();
    let title = match (differs.len(), matches) {
        (0, 0) => "No battle can be played to the end yet".to_owned(),
        (0, _) => "Nothing differs from Showdown".to_owned(),
        (1, _) => "1 battle differs from Showdown".to_owned(),
        (n, _) => format!("{n} battles differ from Showdown"),
    };
    let body = format!(
        "<h1>{title}</h1><p class=\"mute\">Of {}, {matches} match and {unported} need something \
         that isn't ported.</p>{}",
        plural(contents.battles.len(), "battle", "battles"),
        section(contents, "Look at these first", &differs)
    );
    body + &blockers(contents)
}

/// What stops the most battles.
fn blockers(contents: &Contents<'_>) -> String {
    let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in of_kind(contents.battles, "unported") {
        *reasons.entry(&entry.verdict).or_default() += 1;
    }
    if reasons.is_empty() {
        return String::new();
    }
    let mut reasons: Vec<_> = reasons.into_iter().collect();
    reasons.sort_by_key(|(reason, count)| (std::cmp::Reverse(*count), *reason));
    let mut out = "<h2>What stops the most battles</h2><table class=\"list\"><tr><th>Not \
                   ported</th><th class=\"r\">Battles</th></tr>"
        .to_owned();
    for (reason, count) in reasons.into_iter().take(MOST) {
        let what = reason.strip_prefix("unported: ").unwrap_or(reason);
        let _ = write!(
            out,
            "<tr><td>{}</td><td class=\"r\">{count}</td></tr>",
            escape(what)
        );
    }
    out + "</table>"
}

/// What a pull request changes.
fn changes(contents: &Contents<'_>, main: Main<'_>) -> String {
    let before = |name: &str| main.battles.iter().find(|entry| entry.name == name);
    let changed: Vec<_> = contents.battles.iter().filter(|entry| entry.here).collect();
    let now = |kind: &str| -> Vec<&Entry> {
        let new =
            |e: &&&Entry| e.kind() == kind && before(&e.name).is_some_and(|b| b.kind() != kind);
        changed.iter().filter(new).copied().collect()
    };
    let (differs, matches) = (now("mismatch"), now("match"));
    let added: Vec<_> = changed
        .iter()
        .filter(|entry| before(&entry.name).is_none())
        .copied()
        .collect();
    let rest: Vec<_> = changed
        .iter()
        .filter(|entry| {
            ![&differs, &matches, &added]
                .iter()
                .any(|list| list.contains(entry))
        })
        .copied()
        .collect();
    let has = |name: &str| contents.battles.iter().any(|entry| entry.name == name);
    let gone: Vec<_> = main.battles.iter().filter(|e| !has(&e.name)).collect();

    let title = if changed.is_empty() && gone.is_empty() {
        "This pull request changes no battle".to_owned()
    } else {
        format!(
            "This pull request changes {}",
            plural(changed.len() + gone.len(), "battle", "battles")
        )
    };
    let mut body = format!(
        "<h1>{title}</h1><p class=\"mute\">Compared with <a href=\"{0}/index.html\">main</a>. The \
         other battles are the same, and link there.</p>",
        escape(main.site)
    );
    for (title, entries) in [
        ("Now differs from Showdown", &differs),
        ("Now matches Showdown", &matches),
        ("New", &added),
        ("Looks different", &rest),
    ] {
        body += &section(contents, title, entries);
    }
    body += &section(contents, "Only on main", &gone);
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tests::entry;

    #[test]
    fn it_starts_with_what_differs_then_what_to_do_next() {
        let battles = [
            entry("attack/crit", "match", true),
            entry("attack/miss", "mismatch: step 2, log 4", true),
            entry("turn/heal", "unported: rain", true),
        ];
        let page = page(&Contents {
            battles: &battles,
            main: None,
        });
        assert!(page.contains("<h1>1 battle differs from Showdown</h1>"));
        assert!(page.contains("Of 3 battles, 1 match and 1 need"));
        assert!(page.contains("attack/miss.html") && !page.contains("attack/crit.html"));
        assert!(page.contains("<td>rain</td><td class=\"r\">1</td>"));
    }

    #[test]
    fn a_pull_requests_overview_is_what_it_changes() {
        let battles = [
            entry("attack/a", "match", true),
            entry("attack/b", "mismatch: x", true),
            entry("attack/new", "match", true),
            entry("attack/other", "match", true),
            entry("attack/same", "match", false),
        ];
        let main = [
            entry("attack/a", "unported: rain", true),
            entry("attack/b", "match", true),
            entry("attack/gone", "match", false),
            entry("attack/other", "match", true),
            entry("attack/same", "match", true),
        ];
        let page = page(&Contents {
            battles: &battles,
            main: Some(Main {
                site: "https://main.example",
                battles: &main,
            }),
        });
        assert!(page.contains("changes 5 battles"));
        let at = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}"));
        for (title, name) in [
            ("Now differs", "attack/b.html"),
            ("Now matches", "attack/a.html"),
            (">New<", "attack/new.html"),
            ("Looks different", "attack/other.html"),
            ("Only on main", "https://main.example/attack/gone.html"),
        ] {
            assert!(at(title) < at(name), "{name}");
        }
        assert!(!page.contains("attack/same"));
    }
}
