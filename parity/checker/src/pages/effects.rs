//! The list of effects, and a page for each: which scenarios are written to test it, which
//! others run it, and the code none of them runs. The list ends with what isn't counted.
//!
//! How many random battles ran an effect is on its page, but changes no status: they run it by
//! chance rather than to test it.

use std::fmt::Write;

use super::battles::table;
use super::list_filter::{self, button};
use super::{Contents, KINDS, effect_file};
use crate::exercised::{Coverage, Effect, Exclusion};
use crate::frame::{Page, Section, escape, trail};

/// Statuses, from least tested to most, with words for each.
const STATES: [(&str, &str); 4] = [
    ("none", "In no scenario"),
    ("runs", "Runs, not tested"),
    ("partly", "Tested, code missed"),
    ("all", "Tested, all code run"),
];

fn status(effect: &Effect) -> String {
    let state = effect.state();
    let words = STATES
        .iter()
        .find(|(name, _)| *name == state)
        .map_or(state, |(_, words)| words);
    format!("<span class=\"status {state}\">{words}</span>")
}

pub(super) fn list(contents: &Contents<'_>) -> String {
    let body = contents.coverage.map_or_else(
        || {
            "<h1>Effects</h1><p>What the scenarios test isn't known here: the data for it is \
             missing, or in a form this site can't read.</p>"
                .to_owned()
        },
        |coverage| list_body(contents, coverage),
    );
    Page {
        title: "Effects: parity",
        section: Section::Effects,
        top: "",
        body: &body,
        style: "",
        script: list_filter::SCRIPT,
    }
    .html()
}

fn list_body(contents: &Contents<'_>, coverage: &Coverage) -> String {
    let exercised = &coverage.exercised;
    let all = &exercised.effects;
    let commit: String = exercised.showdown.chars().take(7).collect();
    let mut body = format!(
        "<h1>Effects</h1><p class=\"mute\">Every ability, item, move and condition with code of its \
         own on Showdown <code>{}</code>. This says what the scenarios run there, not whether the \
         engine gets it right: that isn't counted yet.</p>\
         <div class=\"chips\" role=\"group\">{}",
        escape(&commit),
        button("kind", "", "All kinds", Some(all.len()))
    );
    let of_kind = |kind: &str, name: &str| name.split(':').next() == Some(kind);
    for (kind, title) in KINDS {
        let count = all.keys().filter(|name| of_kind(kind, name)).count();
        body += &button("kind", kind, title, Some(count));
    }
    body += "</div><div class=\"chips\" role=\"group\">";
    body += &button("is", "", "Any status", None);
    for (state, words) in STATES {
        let count = all
            .values()
            .filter(|effect| effect.state() == state)
            .count();
        body += &button("is", state, words, Some(count));
    }
    body += "</div><div class=\"chips\"><input id=\"filter\" type=\"search\" \
             placeholder=\"Filter by name\" aria-label=\"Filter by name\">\
             <span id=\"shown\" class=\"mute\"></span></div>";
    for (kind, title) in KINDS {
        let _ = write!(
            body,
            "<section><h2>{title}</h2><div class=\"scroll\"><table class=\"list\"><tr><th>Effect</th>\
             <th>Status</th><th class=\"r\">Written to test it</th><th class=\"r wide\">Also runs \
             in</th><th class=\"r\">Code missed</th></tr>"
        );
        for (name, effect) in sorted(coverage, kind) {
            let tests = effect.subject_of.len();
            let dash = |n: usize| {
                if n == 0 {
                    "–".to_owned()
                } else {
                    n.to_string()
                }
            };
            let _ = write!(
                body,
                "<tr data-row data-kind=\"{kind}\" data-is=\"{}\"><td>{}</td><td>{}</td>\
                 <td class=\"r\">{}</td><td class=\"r wide\">{}</td><td class=\"r\">{}</td></tr>",
                effect.state(),
                contents.effect(name, ""),
                status(effect),
                dash(tests),
                dash(effect.scenarios.len().saturating_sub(tests)),
                dash(effect.blocks_missed())
            );
        }
        body += "</table></div></section>";
    }
    body + &excluded_html(&coverage.excluded)
}

/// A kind's effects, by the names people know them by.
fn sorted<'a>(coverage: &'a Coverage, kind: &str) -> Vec<(&'a str, &'a Effect)> {
    let mut effects: Vec<_> = coverage
        .exercised
        .effects
        .iter()
        .filter(|(name, _)| name.split(':').next() == Some(kind))
        .map(|(name, effect)| (name.as_str(), effect))
        .collect();
    effects.sort_by_key(|(name, _)| (coverage.name(name).to_lowercase(), *name));
    effects
}

/// Each effect's page, with the file it goes in.
pub(super) fn pages<'a>(
    contents: &'a Contents<'a>,
    coverage: &'a Coverage,
) -> impl Iterator<Item = (String, String)> + 'a {
    KINDS.into_iter().flat_map(move |(kind, title)| {
        let effects = sorted(coverage, kind);
        let files: Vec<_> = effects.iter().map(|(name, _)| effect_file(name)).collect();
        (0..effects.len()).filter_map(move |at| {
            let near = |at: Option<usize>| {
                at.and_then(|at| files.get(at)?.as_ref())
                    .map(|file| format!("../{file}"))
            };
            let (name, effect) = effects[at];
            let trail = trail(
                &[
                    "<a href=\"../effects.html\">Effects</a>".to_owned(),
                    format!("<a href=\"../effects.html?kind={kind}\">{title}</a>"),
                    escape(coverage.name(name)),
                ],
                near(at.checked_sub(1)).as_deref(),
                near(Some(at + 1)).as_deref(),
            );
            let body = trail + &one(contents, coverage, name, effect);
            let page = Page {
                title: &format!("{}: parity", coverage.name(name)),
                section: Section::Effects,
                top: "../",
                body: &body,
                style: STYLE,
                script: "",
            };
            Some((files[at].clone()?, page.html()))
        })
    })
}

const STYLE: &str = ".steps{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:6px;margin:16px 0 0;padding:0;list-style:none;max-width:760px}.steps li{border-top:4px solid var(--line);padding-top:7px;color:var(--mute);font-size:14px}.steps li.on{border-color:var(--good);color:var(--fg)}.steps b{display:block}";

fn one(contents: &Contents<'_>, coverage: &Coverage, name: &str, effect: &Effect) -> String {
    let about = coverage.names.get(name).map_or("", |name| &name.about);
    let mut out = format!("<h1>{}</h1>", escape(coverage.name(name)));
    if !about.is_empty() {
        let _ = write!(out, "<p>{}</p>", escape(about));
    }
    let tested = !effect.subject_of.is_empty();
    out += "<ol class=\"steps\">";
    for (on, step, what) in [
        (true, "Listed", "it has code in Showdown"),
        (
            tested,
            "Has a scenario",
            if tested {
                "written to test it"
            } else if effect.in_a_scenario() {
                "it runs in one, but none tests it"
            } else {
                "it runs in none"
            },
        ),
        (false, "Ported", "not counted yet"),
        (false, "Verified", "not counted yet"),
    ] {
        let _ = write!(
            out,
            "<li{}><b>{}{step}</b>{what}</li>",
            if on { " class=\"on\"" } else { "" },
            if on { "✓ " } else { "" }
        );
    }
    out += "</ol>";

    let (tests, others): (Vec<_>, Vec<_>) = effect
        .scenarios
        .iter()
        .partition(|scenario| effect.subject_of.contains(scenario));
    out += "<h2>Scenarios written to test it</h2>";
    out += &if tests.is_empty() {
        "<p>None yet. It needs one before it can be verified.</p>".to_owned()
    } else {
        scenarios(contents, &tests)
    };
    if !others.is_empty() {
        let list = scenarios(contents, &others);
        out += "<h2>Other scenarios that run it</h2>";
        if others.len() > 5 {
            let _ = write!(
                out,
                "<details><summary>{} scenarios</summary>{list}</details>",
                others.len()
            );
        } else {
            out += &list;
        }
    }
    out += "<h2>Code no scenario runs</h2>";
    out += &missed(effect);
    if effect.random > 0 {
        let most = coverage.exercised.random_counted_to;
        let count = if effect.random >= most {
            format!("{most} or more")
        } else {
            effect.random.to_string()
        };
        let _ = write!(
            out,
            "<p class=\"mute\">It also came up by chance in {count} of the {} random battles. That \
             doesn't count.</p>",
            coverage.exercised.random_battles
        );
    }
    out
}

/// Scenarios as a table. One this site doesn't know is only named.
fn scenarios(contents: &Contents<'_>, names: &[&String]) -> String {
    let (mut known, mut unknown) = (Vec::new(), Vec::new());
    for name in names {
        match contents.battles.iter().find(|entry| entry.name == **name) {
            Some(entry) => known.push(entry),
            None => unknown.push(escape(name)),
        }
    }
    let mut out = String::new();
    if !known.is_empty() {
        out += &table(contents, &known, "../");
    }
    if !unknown.is_empty() {
        let _ = write!(out, "<p>{}</p>", unknown.join(", "));
    }
    out
}

fn missed(effect: &Effect) -> String {
    if effect.blocks_missed() == 0 {
        return "<p>None: scenarios run all of it.</p>".to_owned();
    }
    let mut out = String::new();
    for callback in &effect.not_run {
        let _ = write!(out, "<p><code>{}</code>: all of it</p>", escape(callback));
    }
    for (callback, blocks) in &effect.missed {
        let _ = write!(out, "<p><code>{}</code>:</p>", escape(callback));
        for block in blocks {
            let _ = write!(out, "<pre>{}</pre>", escape(block));
        }
    }
    out
}

fn excluded_html(excluded: &[Exclusion]) -> String {
    if excluded.is_empty() {
        return String::new();
    }
    let mut out = "<h2>Not counted</h2><p class=\"mute\">No Champions battle can reach these. \
                   Code for older generations isn't counted either.</p>"
        .to_owned();
    for exclusion in excluded {
        let count = exclusion.effects.len() + exclusion.blocks.len();
        let _ = write!(
            out,
            "<details><summary>{count}: {}</summary>",
            escape(&exclusion.reason)
        );
        if !exclusion.effects.is_empty() {
            let _ = write!(out, "<p>{}</p>", escape(&exclusion.effects.join(", ")));
        }
        for block in &exclusion.blocks {
            let _ = write!(
                out,
                "<p>{} <code>{}</code>:</p><pre>{}</pre>",
                escape(&block.effect),
                escape(&block.callback),
                escape(&block.code)
            );
        }
        out += "</details>";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;
    use crate::pages::tests::entry;

    #[test]
    fn an_effects_page_separates_what_tests_it_from_what_runs_it() {
        let coverage = coverage();
        let battles = [entry("turn/rain", "match", true)];
        let contents = Contents {
            battles: &battles,
            coverage: Some(&coverage),
            main: None,
        };
        let pages: Vec<_> = pages(&contents, &coverage).collect();
        let (file, drizzle) = &pages[0];
        assert_eq!(file, "effects/ability-drizzle.html");
        let at = |text: &str| drizzle.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(drizzle.contains("<h1>Drizzle</h1><p>Sets rain</p>"));
        assert!(at("written to test it</h2>") < at("\"../turn/rain.html\""));
        // A scenario with no page is only text.
        assert!(at("../turn/rain.html") < at("<p>gone/x</p>"));
        assert!(drizzle.contains("<code>onEnd</code>:</p><pre>return;</pre>"));
        assert!(drizzle.contains("by chance in 20 or more of the 1000"));
        let (_, unused) = &pages[1];
        assert!(unused.contains("None yet.") && unused.contains("<code>onTakeItem</code>: all of"));
        assert!(!unused.contains("by chance"));
    }

    #[test]
    fn the_list_has_every_effect_and_what_is_excluded() {
        let coverage = coverage();
        let page = list(&Contents {
            battles: &[],
            coverage: Some(&coverage),
            main: None,
        });
        assert!(page.contains("data-kind=\"ability\" data-is=\"partly\"><td><a href=\"effects/ability-drizzle.html\">Drizzle</a>"));
        assert!(page.contains("data-is=\"none\" aria-pressed=\"false\">In no scenario 1</button>"));
        assert!(page.contains("<summary>1: nothing has it</summary><p>ability:airlock</p>"));
    }

    #[test]
    fn without_data_the_list_says_so() {
        let page = list(&Contents {
            battles: &[],
            coverage: None,
            main: None,
        });
        assert!(page.contains("isn't known here"));
    }
}
