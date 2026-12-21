//! The list of battles, by folder, with the ones that differ from Showdown first.

use std::collections::BTreeSet;
use std::fmt::Write;

use super::list_filter::{self, button};
use super::{Contents, Entry};
use crate::frame::{Page, Section, escape, verdict};
use crate::verdict::Kind;

/// A folder's name in words. An unknown one keeps its name.
pub(super) fn folder_title(folder: &str) -> &str {
    match folder {
        "" => "Other",
        "start" => "Starting a battle",
        "turn" => "Turns without attacks",
        "attack" => "Attacks",
        "mega-stone" => "Mega Stones",
        "item" => "Items",
        "ability" => "Abilities",
        "move" => "Moves",
        "condition" => "Conditions",
        "random" => "Random battles that differ",
        folder => folder,
    }
}

/// What a kind of verdict is called on a page.
fn label(kind: Kind) -> &'static str {
    match kind {
        Kind::Mismatch => "Differs",
        Kind::Unported => "Not ported",
        Kind::Match => "Matches",
    }
}

pub(super) fn page(contents: &Contents<'_>) -> String {
    let folders: BTreeSet<_> = contents.battles.iter().map(Entry::folder).collect();
    let count = |kind| {
        let battles = contents.battles.iter();
        battles.filter(|e| e.verdict.kind() == kind).count()
    };
    let mut body = "<h1>Battles</h1><p class=\"mute\">Each is played on Showdown and on the \
                    engine. Most are scenarios, written to test something.</p>\
                    <div class=\"chips\" role=\"group\">"
        .to_owned();
    body += &button("is", "", "All", Some(contents.battles.len()));
    for kind in Kind::ALL {
        body += &button("is", kind.name(), label(kind), Some(count(kind)));
    }
    if contents.main.is_some() {
        let here = contents.battles.iter().filter(|e| e.here).count();
        body += &button("is", "changed", "Changed here", Some(here));
    }
    body += "<input id=\"filter\" type=\"search\" placeholder=\"Filter by name or what it's for\" \
             aria-label=\"Filter by name or what it's for\"></div>";
    for folder in folders {
        let _ = write!(
            body,
            "<section><h2>{}</h2>{}</section>",
            escape(folder_title(folder)),
            table(contents, &contents.in_folder(folder), "")
        );
    }
    Page {
        title: "Battles: parity",
        section: Section::Battles,
        top: "",
        body: &body,
        style: "",
        script: list_filter::SCRIPT,
    }
    .html()
}

/// Battles as a table, for a page whose way back to the top is `top`.
pub(super) fn table(contents: &Contents<'_>, entries: &[&Entry], top: &str) -> String {
    let mut out = "<div class=\"scroll\"><table class=\"list\"><tr><th>Battle</th>\
                   <th class=\"wide\">What it's for</th><th>Engine</th></tr>"
        .to_owned();
    for entry in entries {
        let name = escape(&entry.name);
        let link = contents.address(entry, top).map_or_else(
            || name.clone(),
            |address| format!("<a href=\"{}\">{name}</a>", escape(&address)),
        );
        let _ = write!(
            out,
            "<tr data-row data-is=\"{}{}\"><td class=\"mono\">{link}</td><td class=\"wide\">{}</td><td>{}</td></tr>",
            entry.verdict.kind().name(),
            if entry.here { " changed" } else { "" },
            escape(&entry.about),
            verdict(&entry.verdict)
        );
    }
    out + "</table></div>"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tests::entry;
    use crate::verdict::Verdict;
    use crate::verdict::tests::{line_differs, unported};

    #[test]
    fn battles_are_grouped_by_folder_with_differences_first() {
        let battles = [
            entry("attack/crit", Verdict::Match, true),
            entry("attack/miss", line_differs(2, 4, "a", "b"), true),
            entry("turn/heal", unported("battle start"), true),
        ];
        let contents = Contents {
            battles: &battles,
            coverage: None,
            main: None,
        };
        let page = page(&contents);
        assert_eq!(page.matches("<section>").count(), 2);
        let at = |text: &str| page.find(text).unwrap();
        assert!(at(">Attacks<") < at("attack/miss.html"));
        assert!(at("attack/miss.html") < at("attack/crit.html"));
        assert!(at("attack/crit.html") < at(">Turns without attacks<"));
        assert!(page.contains(">Differs 1</button>") && page.contains(">All 3</button>"));
        assert!(page.contains("Not ported: battle start"));
        assert!(!page.contains("Changed here"));
        // Going from one battle to the next follows the list.
        let next = |name| contents.neighbours(name, "../")[1].clone();
        assert_eq!(next("attack/miss").unwrap(), "../attack/crit.html");
        assert_eq!(next("attack/crit"), None);
    }
}
