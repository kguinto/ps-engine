//! The page about Showdown's battle engine: turn order, damage, switching and the rest of the
//! code that isn't in any effect. It has how far the battle engine has got, counted in methods,
//! up to how many are verified (`verified.json`); a table of its classes; the code no scenario runs, by class and method; every answer to its
//! own rolls (`outcomes.rs`); and what of it isn't counted (`not_counted.rs`).
//!
//! It's apart from the effects, with its own totals, so that gaps in one can't hide in the
//! other. `exercised.json` counts the methods of each class, but not its blocks, so the page
//! says "x of y methods" and never "x of y blocks".

use std::fmt::Write;

use super::Contents;
use super::coverage_levels::{self, Total};
use super::effects::missed_code;
use super::not_counted::{self, Part};
use super::outcomes;
use crate::coverage::Coverage;
use crate::exercised::EngineClass;
use crate::frame::{Page, Section, escape};

/// What each of the classes does, as `parity/harness/src/engine-code.ts` names them. A class
/// that isn't here is shown without.
const ABOUT: [(&str, &str); 7] = [
    (
        "battle",
        "The battle as a whole: events, turns, choices, requests, fainting and the end",
    ),
    (
        "actions",
        "Moves and switching: each step of a hit, damage, secondary effects, Mega Evolution",
    ),
    ("queue", "The order of a turn's actions"),
    ("field", "Weather, terrain and effects on the whole field"),
    (
        "side",
        "One player: their Pokémon, side conditions, choices and requests",
    ),
    (
        "pokemon",
        "One Pokémon: stats, types, HP, status, volatiles, items and abilities",
    ),
    (
        "rules",
        "The handlers of the format's rules, such as Team Preview",
    ),
];

/// Styles for this page.
const STYLE: &str = include_str!("../styles/battle-engine.css");

pub(super) fn page(contents: &Contents<'_>) -> String {
    let body = match contents.coverage {
        None => "<h1>Showdown's battle engine</h1><p>What the scenarios test isn't known here: \
                 the data for it is missing, or in a form this site can't read.</p>"
            .to_owned(),
        Some(coverage) if coverage.exercised.engine.is_empty() => {
            "<h1>Showdown's battle engine</h1><p>The data here is from before the battle engine \
             was measured.</p>"
                .to_owned()
        }
        Some(coverage) => body(coverage),
    };
    Page {
        title: "Battle engine: parity",
        section: Section::BattleEngine,
        top: "",
        body: &body,
        style: &format!("{}{STYLE}{}", coverage_levels::STYLE, not_counted::STYLE),
        script: "",
    }
    .html()
}

fn body(coverage: &Coverage) -> String {
    let (exercised, verified) = (&coverage.exercised, &coverage.verified);
    let commit: String = exercised.showdown.chars().take(7).collect();
    let methods = exercised.engine_methods();
    let run = methods - exercised.engine_methods_not_run();
    let mut out = format!(
        "<h1>Showdown's battle engine</h1><p class=\"mute\">Turn order, damage, switching and the \
         rest of what isn't in any effect, on Showdown <code>{}</code>: what the scenarios run \
         there, and how much of that is verified: run by scenarios the engine matches from \
         start to end.</p>{}",
        escape(&commit),
        coverage_levels::strip(
            "How far the battle engine has got",
            &[
                Total {
                    name: "Listed",
                    count: Some(methods),
                    of: methods,
                    means: "methods with code in Showdown",
                    address: None,
                },
                Total {
                    name: "Run by a scenario",
                    count: Some(run),
                    of: methods,
                    means: "some scenario runs some of it",
                    address: None,
                },
                Total {
                    name: "Verified",
                    count: verified.is_measured().then(|| verified.methods_verified()),
                    of: methods,
                    means: "scenarios the engine matches run all of it",
                    address: None,
                },
            ],
        )
    );
    out += &classes(coverage);
    out += &missed(coverage);
    out += &outcomes::of_engine(exercised);
    out + &not_counted::section(&coverage.excluded, Part::BattleEngine)
}

/// The anchor of a class's missed code. Only a plain name gives one, since it comes from the
/// data.
fn anchor(class: &str) -> Option<String> {
    let plain = (1..=40).contains(&class.len()) && class.bytes().all(|b| b.is_ascii_lowercase());
    plain.then(|| format!("class-{class}"))
}

/// A row for each class. The verified columns count different things, so they say so.
fn classes(coverage: &Coverage) -> String {
    let excluded_in = |class: &str| {
        let effect = format!("engine:{class}");
        coverage
            .excluded
            .iter()
            .flat_map(|exclusion| &exclusion.blocks)
            .filter(|block| block.effect == effect)
            .count()
    };
    // The list of exclusions is below, but only when something in this part is left out.
    let any_excluded = coverage.exercised.engine.keys().any(|c| excluded_in(c) > 0);
    let blocks_excluded = if any_excluded {
        "<a href=\"#not-counted\">Blocks excluded</a>"
    } else {
        "Blocks excluded"
    };
    let mut out = format!(
        "<h2>Classes</h2><p class=\"mute\">Verified counts methods, out of the class's \
         methods. Not verified counts blocks of code, in the methods the matching scenarios \
         don't run all of.</p><div class=\"scroll\"><table class=\"list\"><tr>\
         <th>Class</th><th class=\"wide\">What it does</th><th class=\"r\">Methods</th>\
         <th class=\"r\">Verified (methods)</th><th class=\"r\">Not verified (blocks)</th>\
         <th class=\"r\">{blocks_excluded}</th></tr>"
    );
    let count = |n: usize| {
        if n == 0 {
            "–".to_owned()
        } else {
            n.to_string()
        }
    };
    for (name, class) in &coverage.exercised.engine {
        let about = ABOUT
            .iter()
            .find(|(known, _)| known == name)
            .map_or("", |(_, about)| about);
        let shown = match anchor(name).filter(|_| class.blocks_missed() > 0) {
            Some(anchor) => format!("<a href=\"#{anchor}\">{}</a>", escape(name)),
            None => escape(name),
        };
        let verified = coverage.verified.engine.get(name);
        let (verified, unverified) = match verified.filter(|_| coverage.verified.is_measured()) {
            None => ("–".to_owned(), "–".to_owned()),
            Some(verified) => {
                let partly = verified.not_run.len() + verified.missed.len();
                let blocks = match verified.blocks_missed() {
                    0 => "<span class=\"status all\">none</span>".to_owned(),
                    n => n.to_string(),
                };
                let methods = verified.methods.saturating_sub(partly);
                (format!("{methods} of {}", verified.methods), blocks)
            }
        };
        let _ = write!(
            out,
            "<tr><td><code>{shown}</code></td><td class=\"mute wide\">{about}</td>\
             <td class=\"r\">{}</td><td class=\"r\">{verified}</td>\
             <td class=\"r\">{unverified}</td><td class=\"r mute\">{}</td></tr>",
            class.methods,
            count(excluded_in(name))
        );
    }
    out + "</table></div>"
}

/// The code no scenario runs, by class and method.
fn missed(coverage: &Coverage) -> String {
    let exercised = &coverage.exercised;
    let mut out = format!(
        "<h2 id=\"missed\">Code no scenario runs</h2><p class=\"mute\">{}.</p>",
        match exercised.engine_blocks_missed() {
            0 => "None: scenarios run all of it".to_owned(),
            1 => "1 block".to_owned(),
            n => format!("{n} blocks"),
        }
    );
    for (name, class) in exercised
        .engine
        .iter()
        .filter(|(_, c)| c.blocks_missed() > 0)
    {
        out += &class_missed(name, class);
    }
    out
}

fn class_missed(name: &str, class: &EngineClass) -> String {
    let id = anchor(name).map_or_else(String::new, |anchor| format!(" id=\"{anchor}\""));
    format!(
        "<h3 class=\"class\"{id}><code>{}</code>: {} missed, in {} methods</h3>{}",
        escape(name),
        class.blocks_missed(),
        class.methods,
        missed_code(&class.not_run, &class.missed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::tests::coverage;
    use crate::exercised::Exercised;

    fn page_of(coverage: Option<&Coverage>) -> String {
        page(&Contents {
            battles: &[],
            coverage,
            main: None,
        })
    }

    #[test]
    fn each_class_has_a_row_and_the_code_no_scenario_runs() {
        let page = page_of(Some(&coverage()));
        assert!(page.contains("<a href=\"engine.html\" aria-current=\"page\">Battle engine</a>"));
        assert!(page.contains("<b>Listed</b><strong>97</strong>methods"));
        // The strip has three levels: there's no list of the methods the engine has.
        assert!(page.contains("style=\"--n:3\"") && !page.contains("Ported"));
        assert!(page.contains("<b>Run by a scenario</b><strong>96</strong>"));
        assert!(page.contains(
            "<td><code><a href=\"#class-pokemon\">pokemon</a></code></td><td class=\"mute wide\">\
             One Pokémon"
        ));
        assert!(page.contains("<b>Verified</b><strong>95</strong>scenarios the engine matches"));
        // Methods, verified, not verified, excluded.
        assert!(page.contains(
            "<td class=\"r\">97</td><td class=\"r\">95 of 97</td><td class=\"r\">2</td>\
             <td class=\"r mute\">1</td>"
        ));
        assert!(page.contains("<a href=\"#not-counted\">Blocks excluded</a>"));
        let at = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(at("<p class=\"mute\">2 blocks.</p>") < at("id=\"class-pokemon\""));
        assert!(page.contains("<p><code>getNature</code>: all of it</p>"));
        assert!(page.contains("<p><code>heal</code>:</p><pre>return &lt;b&gt;;</pre>"));
        assert!(at("id=\"rolls\"") < at("id=\"not-counted\""));
        assert!(page.contains("<td><code>pokemon.getNature</code></td><td><pre>x;</pre>"));
        assert!(!page.contains("move:taunt"));
    }

    #[test]
    fn a_class_with_nothing_missed_has_nothing_to_link_to() {
        let mut coverage = coverage();
        let pokemon = coverage.exercised.engine.get_mut("pokemon").unwrap();
        pokemon.not_run.clear();
        pokemon.missed.clear();
        let page = page_of(Some(&coverage));
        assert!(page.contains("<td><code>pokemon</code></td>"));
        assert!(page.contains("None: scenarios run all of it."));
        assert!(!page.contains("class-pokemon"));
    }

    #[test]
    fn only_a_plain_class_has_an_anchor() {
        assert_eq!(anchor("pokemon").unwrap(), "class-pokemon");
        for bad in ["", "Pokemon", "a b", "\"x", "a-b"] {
            assert_eq!(anchor(bad), None, "{bad}");
        }
    }

    #[test]
    fn without_data_the_page_says_so() {
        assert!(page_of(None).contains("isn't known here"));
        let unverified = Coverage {
            verified: crate::verified::Verified::default(),
            ..coverage()
        };
        let page = page_of(Some(&unverified));
        assert!(page.contains("<b>Verified</b><strong>–</strong>not counted yet"));
        assert!(page.contains("<td class=\"r\">–</td><td class=\"r\">–</td>"));
        let old = Coverage {
            exercised: Exercised::default(),
            ..coverage()
        };
        assert!(page_of(Some(&old)).contains("from before the battle engine was measured"));
    }
}
