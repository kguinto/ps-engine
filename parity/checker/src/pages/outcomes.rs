//! How the outcomes of rolls are shown on the site: on an effect's page, which ways its rolls
//! have never gone in a scenario; on the battle engine's page, every answer to its own rolls,
//! seen or missing; and among what isn't counted, the answers no battle can give.
//!
//! Each question is named as a roll's name writes it, such as `turns`, and each answer as
//! `exercised.json` has it, such as `false` or `3`, so that what the page says can be found in the
//! file and in `parity/harness/src/outcomes.ts`.

use std::collections::BTreeMap;
use std::fmt::Write;

use parity_files::ExcludedOutcome;

use crate::exercised::{Answer, Exercised, Progress, QuestionOutcomes, Rule};
use crate::frame::escape;

/// With more answers missing than this, they're folded away.
const MOST_SHOWN: usize = 8;

/// Answers as code, separated by commas.
fn answers(list: &[Answer]) -> String {
    let shown: Vec<_> = list
        .iter()
        .map(|a| format!("<code>{}</code>", escape(&a.to_string())))
        .collect();
    shown.join(", ")
}

/// What's missing of one question, or nothing if nothing is.
fn question(name: &str, outcomes: &QuestionOutcomes) -> String {
    if outcomes.missing.is_empty() {
        return String::new();
    }
    let name = escape(name);
    let missing = if outcomes.missing.len() > MOST_SHOWN {
        format!(
            "<details><summary>{} answers</summary>{}</details>",
            outcomes.missing.len(),
            answers(&outcomes.missing)
        )
    } else {
        answers(&outcomes.missing)
    };
    let seen = match outcomes.seen.as_slice() {
        [] => "none".to_owned(),
        seen => answers(seen),
    };
    match outcomes.rule {
        Some(Rule::Two) => format!(
            "<p><code>{name}</code>: needs two different answers, and scenarios give {seen}. \
             It can also give {missing}</p>"
        ),
        None => {
            format!("<p><code>{name}</code>: no scenario gives {missing}. They give {seen}.</p>")
        }
    }
}

/// The outcomes of an effect's rolls that no scenario gives, for its page.
pub(super) fn of_effect(outcomes: &BTreeMap<String, QuestionOutcomes>) -> String {
    let progress = Progress::of(outcomes.values());
    let mut out = format!(
        "<h2>Outcomes of its rolls</h2><p class=\"mute\">Scenarios give {} of the {} answers \
         its rolls need.</p>",
        progress.seen, progress.needed
    );
    if progress.seen == progress.needed {
        return out + "<p>None missing: scenarios see its rolls go every way they can.</p>";
    }
    for (name, question_outcomes) in outcomes {
        out += &question(name, question_outcomes);
    }
    out
}

/// The battle engine's rolls, such as crits and the damage roll, for its page: a row for each
/// question, with an answer seen in a scenario marked as seen, and one never given as missing.
/// Under [`Rule::Two`], once two are seen, the rest are only possible.
pub(super) fn of_engine(exercised: &Exercised) -> String {
    let progress = exercised.engine_outcomes();
    let mut out = format!(
        "<h2 id=\"rolls\">Outcomes of its rolls</h2><p class=\"mute\">Accuracy, crits, the number \
         of hits, side effects' chances and the damage roll, counted once for the whole battle \
         engine. Scenarios give {} of the {} answers they need; the damage roll counts random \
         battles too.</p>",
        progress.seen, progress.needed
    );
    if exercised.outcomes.is_empty() {
        return out + "<p>None measured.</p>";
    }
    out += "<div class=\"scroll\"><table class=\"list\"><tr><th>Roll</th><th>Answers</th>\
            <th class=\"r\">Missing</th></tr>";
    for (name, outcomes) in &exercised.outcomes {
        let needed = outcomes.needed();
        let short = needed.needed - needed.seen;
        let missing_class = if short == 0 { "possible" } else { "missing" };
        let chip = |class: &str, answer: &Answer| {
            format!(
                "<span class=\"answer {class}\">{}</span>",
                escape(&answer.to_string())
            )
        };
        let seen: String = outcomes.seen.iter().map(|a| chip("seen", a)).collect();
        let missing: String = outcomes
            .missing
            .iter()
            .map(|a| chip(missing_class, a))
            .collect();
        // Answers that are needed are always shown; only many that aren't are folded away.
        let missing = if short == 0 && outcomes.missing.len() > MOST_SHOWN {
            format!(
                "<details><summary>{} more possible</summary>{missing}</details>",
                outcomes.missing.len()
            )
        } else {
            missing
        };
        let rule = match outcomes.rule {
            Some(Rule::Two) => " <span class=\"mute\">(needs two)</span>",
            None => "",
        };
        let _ = write!(
            out,
            "<tr><td><code>{}</code>{rule}</td><td><div class=\"answers\">{seen}{missing}</div></td>\
             <td class=\"r\">{}</td></tr>",
            escape(name),
            if short == 0 {
                "–".to_owned()
            } else {
                short.to_string()
            }
        );
    }
    out + "</table></div>"
}

/// Answers that no battle can give, among what isn't counted.
pub(super) fn excluded(outcomes: &[ExcludedOutcome]) -> String {
    let mut out = String::new();
    for ExcludedOutcome {
        effect,
        question,
        answer,
    } in outcomes
    {
        let _ = write!(
            out,
            "<p>{} <code>{}</code>: <code>{}</code></p>",
            escape(effect),
            escape(question),
            escape(&answer.to_string())
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcomes(seen: &[Answer], missing: &[Answer], rule: Option<Rule>) -> QuestionOutcomes {
        QuestionOutcomes {
            seen: seen.to_vec(),
            missing: missing.to_vec(),
            rule,
        }
    }

    #[test]
    fn an_effect_lists_the_answers_no_scenario_gives() {
        let html = of_effect(&BTreeMap::from([
            (
                "focusband".to_owned(),
                outcomes(&[Answer::Yes(true)], &[Answer::Yes(false)], None),
            ),
            (
                "turns".to_owned(),
                outcomes(&[Answer::Number(2), Answer::Number(3)], &[], None),
            ),
        ]));
        assert!(html.contains("Scenarios give 3 of the 4 answers"), "{html}");
        assert!(html.contains(
            "<p><code>focusband</code>: no scenario gives <code>false</code>. They give \
             <code>true</code>.</p>"
        ));
        assert!(!html.contains("<code>turns</code>"));
    }

    #[test]
    fn many_answers_need_two_and_are_folded_away() {
        let moves: Vec<_> = (0..9).map(|n| Answer::Id(format!("m{n}"))).collect();
        let html = of_effect(&BTreeMap::from([(
            "move".to_owned(),
            outcomes(&[], &moves, Some(Rule::Two)),
        )]));
        assert!(html.contains("give 0 of the 2 answers"));
        assert!(html.contains("needs two different answers, and scenarios give none"));
        assert!(html.contains("<details><summary>9 answers</summary>"));
    }

    #[test]
    fn an_effect_with_nothing_missing_says_so() {
        let html = of_effect(&BTreeMap::from([(
            "crit".to_owned(),
            outcomes(&[Answer::Yes(false), Answer::Yes(true)], &[], None),
        )]));
        assert!(html.contains("None missing"));
    }

    #[test]
    fn an_exclusion_names_the_answer() {
        let html = excluded(&[ExcludedOutcome {
            effect: "engine".to_owned(),
            question: "crit".to_owned(),
            answer: Answer::Yes(true),
        }]);
        assert_eq!(html, "<p>engine <code>crit</code>: <code>true</code></p>");
    }

    #[test]
    fn the_battle_engine_shows_every_answer_seen_or_missing() {
        let exercised = Exercised {
            outcomes: BTreeMap::from([
                (
                    "crit".to_owned(),
                    outcomes(&[Answer::Yes(false)], &[Answer::Yes(true)], None),
                ),
                (
                    "hits".to_owned(),
                    outcomes(&[Answer::Number(2), Answer::Number(3)], &[], None),
                ),
                (
                    "target".to_owned(),
                    outcomes(
                        &[Answer::Id("a".to_owned()), Answer::Id("b".to_owned())],
                        &[Answer::Id("<c>".to_owned())],
                        Some(Rule::Two),
                    ),
                ),
            ]),
            ..Exercised::default()
        };
        let html = of_engine(&exercised);
        assert!(html.contains("Scenarios give 5 of the 6 answers"), "{html}");
        assert!(html.contains(
            "<code>crit</code></td><td><div class=\"answers\"><span class=\"answer seen\">false\
             </span><span class=\"answer missing\">true</span></div></td><td class=\"r\">1</td>"
        ));
        assert!(html.contains("<span class=\"answer seen\">3</span></div></td><td class=\"r\">–"));
        // Two are enough, so the third is only possible.
        assert!(html.contains("(needs two)"));
        assert!(html.contains("<span class=\"answer possible\">&lt;c&gt;</span>"));
        assert!(of_engine(&Exercised::default()).contains("None measured."));
    }
}
