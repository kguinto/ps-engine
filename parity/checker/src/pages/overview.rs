//! The first page: what needs attention, with links onwards. For `main`, that's what differs
//! from Showdown, what stops the most battles, and what no scenario tests. For a pull request,
//! it's what the pull request changes.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::battles::table;
use super::levels;
use super::{Contents, Entry, Main};
use crate::exercised::{Coverage, Effect};
use crate::frame::{Page, Section, escape};
use crate::verdict::{Kind, Verdict};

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
        style: &format!("{}{TWO}", levels::STYLE),
        script: "",
    }
    .html()
}

const TWO: &str = ".two{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:0 44px}@media(max-width:800px){.two{grid-template-columns:minmax(0,1fr)}}";

fn of_kind(battles: &[Entry], kind: Kind) -> Vec<&Entry> {
    battles
        .iter()
        .filter(|e| e.verdict.kind() == kind)
        .collect()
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
    let differs = of_kind(contents.battles, Kind::Mismatch);
    let matches = of_kind(contents.battles, Kind::Match).len();
    let unported = of_kind(contents.battles, Kind::Unported).len();
    let title = match (differs.len(), matches) {
        (0, 0) => "No battle can be played to the end yet".to_owned(),
        (0, _) => "Nothing differs from Showdown".to_owned(),
        (1, _) => "1 battle differs from Showdown".to_owned(),
        (n, _) => format!("{n} battles differ from Showdown"),
    };
    let mut body = format!(
        "<h1>{title}</h1><p class=\"mute\">Of {}, {matches} match and {unported} need something \
         that isn't ported.</p>{}{}<div class=\"two\">",
        plural(contents.battles.len(), "battle", "battles"),
        section(contents, "Look at these first", &differs),
        contents.coverage.map_or_else(String::new, |coverage| {
            format!("<h2>Effects</h2>{}", levels::totals(coverage))
        })
    );
    body += &blockers(contents);
    if let Some(coverage) = contents.coverage {
        body += &untested(coverage);
    }
    body += "</div>";
    if let Some(coverage) = contents.coverage {
        let random = &coverage.random;
        let _ = write!(
            body,
            "<h2>Random battles</h2><p>{} of {} match Showdown. They look for problems no scenario \
             covers. One that differs is saved as a scenario, and they never count as testing an \
             effect.</p>",
            random.matched, random.battles
        );
    }
    body
}

/// What stops the most battles, scenarios and random ones.
fn blockers(contents: &Contents<'_>) -> String {
    let mut reasons: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for entry in contents.battles {
        // Random battles are in the numbers below.
        if let Verdict::Unported(what) = &entry.verdict
            && entry.folder() != "random"
        {
            reasons.entry(what).or_default().0 += 1;
        }
    }
    if let Some(coverage) = contents.coverage {
        for (reason, count) in &coverage.random.stopped_by {
            if let Some((Kind::Unported, what)) = Kind::read(reason) {
                reasons.entry(what).or_default().1 += count;
            }
        }
    }
    if reasons.is_empty() {
        return String::new();
    }
    let mut reasons: Vec<_> = reasons.into_iter().collect();
    reasons.sort_by_key(|(what, (scenarios, random))| {
        (std::cmp::Reverse((*random, *scenarios)), *what)
    });
    let mut out = "<div><h2>What stops the most battles</h2><table class=\"list\"><tr><th>Not \
                   ported</th><th class=\"r\">Scenarios</th><th class=\"r\">Random battles</th></tr>"
        .to_owned();
    for (what, (scenarios, random)) in reasons.into_iter().take(MOST) {
        let _ = write!(
            out,
            "<tr><td>{}</td><td class=\"r\">{scenarios}</td><td class=\"r\">{random}</td></tr>",
            escape(what)
        );
    }
    out + "</table></div>"
}

fn untested(coverage: &Coverage) -> String {
    let effects = &coverage.exercised.effects;
    let count = |test: &dyn Fn(&Effect) -> bool| effects.values().filter(|e| test(e)).count();
    let mut out = format!(
        "<div><h2>What isn't tested</h2><table class=\"list\"><tr><th>Of {} effects</th>\
         <th class=\"r\"></th></tr>",
        effects.len()
    );
    for (state, text, count) in [
        ("none", "In no scenario", count(&|e| e.state() == "none")),
        (
            "runs",
            "In a scenario, but none written to test them",
            count(&|e| e.state() == "runs"),
        ),
        (
            "partly",
            "Tested, with some code or outcomes of rolls missed",
            count(&|e| e.state() == "partly"),
        ),
    ] {
        let _ = write!(
            out,
            "<tr><td><a href=\"effects.html?is={state}\">{text}</a></td><td class=\"r\">{count}</td></tr>"
        );
    }
    out + "</table></div>"
}

/// What a pull request changes.
fn changes(contents: &Contents<'_>, main: Main<'_>) -> String {
    let before = |name: &str| main.battles.iter().find(|entry| entry.name == name);
    let changed: Vec<_> = contents.battles.iter().filter(|entry| entry.here).collect();
    let now = |kind: Kind| -> Vec<&Entry> {
        let new = |e: &&&Entry| {
            e.verdict.kind() == kind && before(&e.name).is_some_and(|b| b.verdict.kind() != kind)
        };
        changed.iter().filter(new).copied().collect()
    };
    let (differs, matches) = (now(Kind::Mismatch), now(Kind::Match));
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
    if let (Some(now), Some(before)) = (contents.coverage, main.coverage) {
        body += &effects_changed(contents, now, before);
    }
    body
}

/// Effects that a scenario is now written to test, or no longer is.
fn effects_changed(contents: &Contents<'_>, now: &Coverage, before: &Coverage) -> String {
    let tested = |coverage: &Coverage, effect: &str| {
        let effect = coverage.exercised.effects.get(effect);
        effect.is_some_and(|effect| !effect.subject_of.is_empty())
    };
    let mut out = String::new();
    for (title, gained) in [
        ("Effects now tested by a scenario", true),
        ("Effects no scenario tests any more", false),
    ] {
        let names: Vec<_> = now
            .exercised
            .effects
            .keys()
            .filter(|e| tested(now, e) == gained && tested(before, e) != gained)
            .map(|effect| contents.effect(effect, ""))
            .collect();
        if !names.is_empty() {
            let _ = write!(out, "<h2>{title}</h2><p>{}</p>", names.join(", "));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;
    use crate::pages::tests::entry;
    use crate::verdict::tests::{failed, line_differs, unported};

    #[test]
    fn it_starts_with_what_differs_then_what_to_do_next() {
        let coverage = coverage();
        let battles = [
            entry("attack/crit", Verdict::Match, true),
            entry("attack/miss", line_differs(2, 4, "a", "b"), true),
            entry("turn/heal", unported("rain"), true),
        ];
        let page = page(&Contents {
            battles: &battles,
            coverage: Some(&coverage),
            main: None,
        });
        assert!(page.contains("<h1>1 battle differs from Showdown</h1>"));
        assert!(page.contains("Of 3 battles, 1 match and 1 need"));
        assert!(page.contains("attack/miss.html") && !page.contains("attack/crit.html"));
        // One scenario and seven random battles.
        assert!(page.contains("<td>rain</td><td class=\"r\">1</td><td class=\"r\">7</td>"));
        assert!(page.contains("effects.html?is=none\">In no scenario</a></td><td class=\"r\">1<"));
        assert!(page.contains("3 of 10 match Showdown"));
    }

    #[test]
    fn a_pull_requests_overview_is_what_it_changes() {
        let now = coverage();
        let mut before = coverage();
        let drizzle = before.exercised.effects.get_mut("ability:drizzle").unwrap();
        drizzle.subject_of.clear();
        let battles = [
            entry("attack/a", Verdict::Match, true),
            entry("attack/b", failed(None, "x"), true),
            entry("attack/new", Verdict::Match, true),
            entry("attack/other", Verdict::Match, true),
            entry("attack/same", Verdict::Match, false),
        ];
        let main = [
            entry("attack/a", unported("rain"), true),
            entry("attack/b", Verdict::Match, true),
            entry("attack/gone", Verdict::Match, false),
            entry("attack/other", Verdict::Match, true),
            entry("attack/same", Verdict::Match, true),
        ];
        let page = page(&Contents {
            battles: &battles,
            coverage: Some(&now),
            main: Some(Main {
                site: "https://main.example",
                battles: &main,
                coverage: Some(&before),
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
        assert!(page.contains("now tested by a scenario</h2><p><a href=\"effects/ability-drizzle"));
    }
}
