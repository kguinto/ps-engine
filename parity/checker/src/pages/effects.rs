//! The list of effects, and a page for each: which scenarios are written to test it, which
//! others run it, the code none of them runs, and the outcomes of its rolls none of them gives
//! (`outcomes.rs`). The list ends with Showdown's battle engine
//! (`engine.rs`) and what isn't counted.
//!
//! How many random battles ran an effect is on its page, but changes no status: they run it by
//! chance rather than to test it.

use std::collections::BTreeMap;
use std::fmt::Write;

use parity_files::Exclusion;

use super::battles::table;
use super::engine;
use super::levels::{self, Level};
use super::list_filter::{self, button};
use super::outcomes;
use super::{Contents, KINDS, effect_file};
use crate::exercised::{Coverage, Effect};
use crate::frame::{Page, Section, escape, trail};

/// Statuses, from least tested to most, with words for each.
const STATES: [(&str, &str); 4] = [
    ("none", "In no scenario"),
    ("runs", "Runs, not tested"),
    ("partly", "Tested, something missed"),
    ("all", "Tested, nothing missed"),
];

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
        style: levels::STYLE,
        script: list_filter::SCRIPT,
    }
    .html()
}

fn list_body(contents: &Contents<'_>, coverage: &Coverage) -> String {
    let commit: String = coverage.exercised.showdown.chars().take(7).collect();
    let mut body = format!(
        "<h1>Effects</h1><p class=\"mute\">Every ability, item, move and condition with code of its \
         own on Showdown <code>{}</code>. This says what the scenarios run there, not whether the \
         engine gets it right: that isn't counted yet.</p>{}{}",
        escape(&commit),
        levels::totals(coverage),
        filters(coverage)
    );
    for (kind, title) in KINDS {
        body += &table_of_kind(contents, coverage, kind, title);
    }
    body + &engine::section(&coverage.exercised) + &excluded_html(&coverage.excluded)
}

/// The buttons and box that filter the list, with how many effects each button shows.
fn filters(coverage: &Coverage) -> String {
    let effects = &coverage.exercised.effects;
    let mut out = "<div class=\"chips\" role=\"group\">".to_owned();
    out += &button("kind", "", "All kinds", Some(effects.len()));
    for (kind, title) in KINDS {
        let count = sorted(coverage, kind).len();
        out += &button("kind", kind, title, Some(count));
    }
    let count = |test: &dyn Fn(&Effect) -> bool| effects.values().filter(|e| test(e)).count();
    out += "</div><div class=\"chips\" role=\"group\">";
    out += &button("is", "", "Any status", None);
    let tested = count(&|effect| !effect.subject_of.is_empty());
    out += &button("is", "tested", "Has a scenario", Some(tested));
    for (state, words) in STATES {
        out += &button("is", state, words, Some(count(&|e| e.state() == state)));
    }
    out + "</div><div class=\"chips\"><input id=\"filter\" type=\"search\" \
           placeholder=\"Filter by name\" aria-label=\"Filter by name\">\
           <span id=\"shown\" class=\"mute\"></span></div>"
}

/// One kind's effects, with a column for each level.
fn table_of_kind(contents: &Contents<'_>, coverage: &Coverage, kind: &str, title: &str) -> String {
    let mut out = format!(
        "<section><h2>{title}</h2><div class=\"scroll\"><table class=\"list\"><tr><th>Effect</th>"
    );
    for level in Level::ALL {
        let _ = write!(out, "<th>{}</th>", level.name());
    }
    out += "<th class=\"r\">Code missed</th><th class=\"r\">Outcomes missed</th></tr>";
    for (name, effect) in sorted(coverage, kind) {
        let _ = write!(
            out,
            "<tr data-row data-kind=\"{kind}\" data-is=\"{}{}\"><td>{}</td>",
            effect.state(),
            if effect.subject_of.is_empty() {
                ""
            } else {
                " tested"
            },
            contents.effect(name, "")
        );
        for level in Level::ALL {
            out += &levels::cell(level, effect);
        }
        let count = |n: usize| {
            if n == 0 {
                "–".to_owned()
            } else {
                n.to_string()
            }
        };
        let _ = write!(
            out,
            "<td class=\"r\">{}</td><td class=\"r\">{}</td></tr>",
            count(effect.blocks_missed()),
            count(effect.outcomes_missing())
        );
    }
    out + "</table></div></section>"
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
                style: levels::STYLE,
                script: "",
            };
            Some((files[at].clone()?, page.html()))
        })
    })
}

fn one(contents: &Contents<'_>, coverage: &Coverage, name: &str, effect: &Effect) -> String {
    let about = coverage.names.get(name).map_or("", |name| &name.about);
    let mut out = format!("<h1>{}</h1>", escape(coverage.name(name)));
    if !about.is_empty() {
        let _ = write!(out, "<p>{}</p>", escape(about));
    }
    out += &levels::of_one(effect);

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
    if !effect.outcomes.is_empty() {
        out += &outcomes::of_effect(&effect.outcomes);
    }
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
    missed_code(&effect.not_run, &effect.missed)
}

/// The functions that no scenario runs, and the blocks of the others that none does.
pub(super) fn missed_code(not_run: &[String], missed: &BTreeMap<String, Vec<String>>) -> String {
    let mut out = String::new();
    for callback in not_run {
        let _ = write!(out, "<p><code>{}</code>: all of it</p>", escape(callback));
    }
    for (callback, blocks) in missed {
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
    let mut out = "<h2>Not counted</h2><p class=\"mute\">No Champions battle can reach these, \
                   unless the reason says so. Code for older generations isn't counted \
                   either.</p>"
        .to_owned();
    for exclusion in excluded {
        let count = exclusion.effects.len() + exclusion.blocks.len() + exclusion.outcomes.len();
        let _ = write!(
            out,
            "<details><summary>{count}: {}</summary>",
            escape(&exclusion.reason)
        );
        if !exclusion.effects.is_empty() {
            let _ = write!(out, "<p>{}</p>", escape(&exclusion.effects.join(", ")));
        }
        for block in &exclusion.blocks {
            let (effect, callback) = (escape(&block.effect), escape(&block.callback));
            // Data from before `code` could be left out has an empty one instead.
            let code = block.code.as_deref().unwrap_or_default();
            let _ = if code.is_empty() {
                write!(out, "<p>{effect} <code>{callback}</code>: all of it</p>")
            } else {
                let code = escape(code);
                write!(
                    out,
                    "<p>{effect} <code>{callback}</code>:</p><pre>{code}</pre>"
                )
            };
        }
        out += &outcomes::excluded(&exclusion.outcomes);
        out += "</details>";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;
    use crate::pages::tests::entry;
    use crate::verdict::Verdict;

    #[test]
    fn an_effects_page_separates_what_tests_it_from_what_runs_it() {
        let coverage = coverage();
        let battles = [entry("turn/rain", Verdict::Match, true)];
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
        assert!(page.contains("data-kind=\"ability\" data-is=\"partly tested\"><td><a href=\"effects/ability-drizzle.html\">Drizzle</a>"));
        assert!(page.contains("data-is=\"none\" aria-pressed=\"false\">In no scenario 1</button>"));
        assert!(page.contains("<summary>1: nothing has it</summary><p>ability:airlock</p>"));
        assert!(page.contains("<p>move:taunt <code>onHit</code>:</p><pre>throw;</pre>"));
        assert!(page.contains("<p>move:curse <code>onEnd</code>: all of it</p>"));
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
