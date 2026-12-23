//! A battle's own page.
//!
//! It goes turn by turn, with the turns listed beside it. Each turn can be shown three ways,
//! chosen at the top:
//!
//! - **Summary** says what each move did, from `view/summary.rs`. Each line links to itself
//!   in the details.
//! - **Details** has every line of the log with what led to it: rolls, ties, effects, move
//!   order and damage. Checkboxes hide kinds of row.
//! - **Raw diff** has only the lines, exactly as they were written.
//!
//! Both of those have Showdown on one side and the engine on the other. The engine's side is
//! empty for a step it didn't finish. For the step where it first differed, the two logs are
//! lined up by `view/log_diff.rs`.
//!
//! Details and the raw diff are the same table with rows hidden, so nothing is in the page
//! twice. Choosing works without a script; the page's small one remembers the choice, and
//! opens the details for a link to a line. Everything from the recording is escaped, since a
//! log line can hold any text.

use std::fmt::Write;

use super::step_html::{line_id, step_html};
use super::summary::{Turn, turns};
use super::{EngineStep, Row, Setup, View};
use crate::exercised::EffectsIn;
use crate::frame::{Page, Section, escape, trail, verdict};
use crate::verdict::{Kind, Mismatch, Part, Place, Verdict};

/// What the page says about the battle that isn't in its view.
#[derive(Clone, Debug, Default)]
pub struct Around {
    /// The effects it's written to test, each as HTML.
    pub subjects: Vec<String>,
    /// The other effects that ran, each as HTML.
    pub others: Vec<String>,
    /// The address of the battle before it.
    pub previous: Option<String>,
    /// The address of the battle after it.
    pub next: Option<String>,
}

impl Around {
    /// The effects, once `link` has made each one HTML, and no neighbours.
    #[must_use]
    pub fn effects(effects: &EffectsIn<'_>, link: impl Fn(&str) -> String) -> Self {
        let links = |names: &[&str]| names.iter().map(|name| link(name)).collect();
        Self {
            subjects: links(&effects.subjects),
            others: links(&effects.others),
            ..Self::default()
        }
    }
}

/// The view as a page.
#[must_use]
pub fn html(view: &View, around: &Around) -> String {
    let top = "../".repeat(view.name.matches('/').count());
    let mut parts = vec![format!("<a href=\"{top}battles.html\">Battles</a>")];
    parts.extend(view.name.split('/').map(escape));
    let mut body = trail(&parts, around.previous.as_deref(), around.next.as_deref());
    let patch = view.patch.as_deref().unwrap_or("newest");
    let commit: String = view.showdown.chars().take(7).collect();
    let title = if view.about.is_empty() {
        &view.name
    } else {
        &view.about
    };
    let _ = write!(
        body,
        "<h1>{}</h1><p class=\"mute\">Regulation {}, patch {}, Showdown <code>{}</code></p>",
        escape(title),
        escape(&view.regulation),
        escape(patch),
        escape(&commit)
    );
    for (title, effects) in [
        ("Written to test", &around.subjects),
        ("Other effects that ran", &around.others),
    ] {
        if !effects.is_empty() {
            let _ = write!(body, "<p><b>{title}:</b> {}</p>", effects.join(", "));
        }
    }
    body += &verdict_html(view);
    body += &setup_html(&view.setup);
    body += &controls();
    let turns = turns(view);
    body += "<div class=\"battle\"><nav class=\"turns\" aria-label=\"Turns\">";
    for turn in &turns {
        body += &turn_link(view, turn);
    }
    body += "</nav><div>";
    for turn in &turns {
        turn_html(&mut body, view, turn, turns.len() == 1);
    }
    body += "</div></div>";
    Page {
        title: &format!("{}: parity", view.name),
        section: Section::Battles,
        top: &top,
        body: &body,
        style: STYLE,
        script: SCRIPT,
    }
    .html()
}

/// The engine's verdict, with where to look if it differs.
fn verdict_html(view: &View) -> String {
    let differs = view.verdict.kind() == Kind::Mismatch;
    let stopped = view
        .steps
        .iter()
        .position(|step| matches!(step.engine, EngineStep::Stopped { .. }));
    let link = match stopped {
        Some(step) if differs => {
            let to = differing_line(view).map_or_else(
                || format!("step-{step}"),
                |(step, line)| line_id(step, line),
            );
            format!("<a href=\"#{to}\">Go to the first difference</a>")
        }
        _ => String::new(),
    };
    let detail = view
        .verdict
        .detail()
        .map(|detail| format!("<pre>{}</pre>", escape(&detail)))
        .unwrap_or_default();
    format!(
        "<div class=\"verdict{}\">{} {link}{detail}</div>",
        if differs { " bad" } else { "" },
        verdict(&view.verdict)
    )
}

/// The line of the log where the engine first differed, as its step and number. There's none
/// if something else did, such as a roll, or if Showdown has no line there.
fn differing_line(view: &View) -> Option<(usize, usize)> {
    let Verdict::Mismatch(Mismatch::Difference(difference)) = &view.verdict else {
        return None;
    };
    let Place::Step {
        index,
        part: Part::Line(line),
    } = difference.place
    else {
        return None;
    };
    let has = |row: &Row| matches!(row, Row::Line { number, .. } if *number == line);
    let found = view.steps.get(index)?.rows.iter().any(has);
    found.then_some((index, line))
}

/// The three ways to show a turn, and what the details can hide.
fn controls() -> String {
    let mut out = "<div class=\"bar\"><div class=\"ways\" role=\"radiogroup\" aria-label=\"How to show the log\">".to_owned();
    for (id, label, checked) in [
        ("summary", "Summary", " checked"),
        ("details", "Details", ""),
        ("raw", "Raw diff", ""),
    ] {
        let _ = write!(
            out,
            "<input type=\"radio\" name=\"way\" id=\"way-{id}\"{checked}><label for=\"way-{id}\">{label}</label>"
        );
    }
    out += "</div><div class=\"kinds\">";
    for (kind, label) in [
        ("roll", "rolls"),
        ("named", "ties and targets"),
        ("effect", "effects"),
        ("damage", "damage"),
        ("accuracy", "accuracy"),
        ("speed", "speed"),
        ("order", "move order"),
        ("draws", "Showdown's draws for ties and targets"),
        ("engine", "the engine's trace"),
    ] {
        let _ = write!(
            out,
            "<label><input type=\"checkbox\" checked data-kind=\"{kind}\"> {label}</label>"
        );
    }
    out + "</div></div>"
}

fn turn_name(turn: &Turn) -> String {
    match turn.number {
        0 => "Setup".to_owned(),
        n => format!("Turn {n}"),
    }
}

/// Whether the engine first differed from Showdown in this turn.
fn differs_in(view: &View, turn: &Turn) -> bool {
    view.verdict.kind() == Kind::Mismatch
        && turn
            .steps
            .iter()
            .any(|step| matches!(view.steps[*step].engine, EngineStep::Stopped { .. }))
}

fn turn_link(view: &View, turn: &Turn) -> String {
    let mut moves: Vec<&str> = Vec::new();
    for name in turn.parts.iter().filter_map(|part| part.used.as_deref()) {
        if !moves.contains(&name) {
            moves.push(name);
        }
    }
    let what = if turn.number == 0 {
        "Team preview and leads".to_owned()
    } else {
        moves.join(", ")
    };
    format!(
        "<a href=\"#turn-{}\">{}{}<small>{}</small></a>",
        turn.number,
        if differs_in(view, turn) {
            "<span class=\"differs\"></span>"
        } else {
            ""
        },
        turn_name(turn),
        escape(&what)
    )
}

/// A turn, in words and in full. The setup is folded, unless there's nothing else or the
/// engine differed in it.
fn turn_html(out: &mut String, view: &View, turn: &Turn, only: bool) {
    let open = turn.number > 0 || only || differs_in(view, turn);
    let differs = differing_line(view);
    let _ = write!(
        out,
        "<details class=\"turn\" id=\"turn-{}\"{}><summary><h2>{}</h2></summary><div class=\"words\">",
        turn.number,
        if open { " open" } else { "" },
        turn_name(turn)
    );
    // What the engine has where it first differed. The checker compares line by line.
    let engine_has = |(step, line): (usize, usize)| match &view.steps[step].engine {
        EngineStep::Stopped { log: Some(log), .. } if differs == Some((step, line)) => format!(
            "<p class=\"first\"><b>Engine:</b> <code>{}</code></p>",
            escape(log.get(line - 1).map_or("(nothing)", String::as_str))
        ),
        _ => String::new(),
    };
    for part in &turn.parts {
        let _ = write!(
            out,
            "<h3{}>{}</h3>{}",
            if part.line.is_some() && part.line == differs {
                " class=\"first\""
            } else {
                ""
            },
            escape(&part.title),
            part.line.map(engine_has).unwrap_or_default()
        );
        if part.lines.is_empty() {
            out.push_str("<p class=\"mute\">Nothing more in the log.</p>");
            continue;
        }
        out.push_str("<ul>");
        for line in &part.lines {
            let words = escape(&line.words);
            let place = (line.step, line.number);
            let _ = write!(
                out,
                "<li{}><a href=\"#{}\">{}</a> {}{}</li>",
                if differs == Some(place) {
                    " class=\"first\""
                } else {
                    ""
                },
                line_id(line.step, line.number),
                line.number,
                if line.raw {
                    format!("<code>{words}</code>")
                } else {
                    words
                },
                engine_has(place)
            );
        }
        out.push_str("</ul>");
    }
    out.push_str("</div><div class=\"full\">");
    for step in &turn.steps {
        step_html(out, *step, &view.steps[*step], &view.verdict, differs);
    }
    out.push_str("</div></details>\n");
}

/// The Pokémon as the battle begins, side by side, open if anything differs.
fn setup_html(setup: &Setup) -> String {
    let differences = setup.differences().count();
    let summary = match (&setup.engine_error, differences) {
        (Some(why), _) => escape(why),
        (None, 0) => format!(
            "the engine has the same stats, HP, PP, items and abilities for all {} Pokémon",
            setup.pokemon.len()
        ),
        (None, 1) => "<b class=\"bad\">1 difference</b>".to_owned(),
        (None, n) => format!("<b class=\"bad\">{n} differences</b>"),
    };
    let mut tables = String::new();
    for pokemon in &setup.pokemon {
        let _ = write!(
            tables,
            "<table class=\"pokemon\"><caption>{} · {} · {}</caption>\
             <tr><th></th><th>Showdown</th><th>Engine</th></tr>",
            escape(&pokemon.side),
            pokemon.place,
            escape(&pokemon.species)
        );
        for field in &pokemon.fields {
            let _ = write!(
                tables,
                "<tr{}><th>{}</th><td>{}</td><td>{}</td></tr>",
                if field.differs() {
                    " class=\"diff\""
                } else {
                    ""
                },
                escape(&field.field),
                escape(&field.showdown),
                escape(field.engine.as_deref().unwrap_or("—"))
            );
        }
        tables.push_str("</table>");
    }
    format!(
        "<details class=\"setup\"{}><summary><b>Before the battle:</b> {summary}</summary>\
         <div class=\"pokemon\">{tables}</div></details>",
        if differences > 0 { " open" } else { "" }
    )
}

const STYLE: &str = "
.verdict{border:1px solid var(--line);border-radius:8px;padding:9px 14px;margin:12px 0}.verdict.bad{background:var(--badbg);border-color:transparent}.verdict a{margin-left:12px}.verdict pre{background:none;padding:0;margin:6px 0 0}
.bar{position:sticky;top:0;background:var(--bg);padding:10px 0;border-bottom:1px solid var(--line);z-index:1;display:flex;gap:6px 20px;flex-wrap:wrap;align-items:center;font-size:14px}
.ways{display:flex;border:1px solid var(--line);border-radius:8px;overflow:hidden}.ways input{position:absolute;opacity:0;min-height:0}.ways label{padding:6px 14px;cursor:pointer}.ways input:checked+label{background:var(--fg);color:var(--bg)}.ways input:focus-visible+label{outline:2px solid var(--link);outline-offset:-3px}
.kinds{display:flex;gap:4px 14px;flex-wrap:wrap}.kinds input{min-height:0}
body:not(:has(#way-details:checked)) .kinds{display:none}body:has(#way-summary:checked) .full,body:not(:has(#way-summary:checked)) .words{display:none}
body:has(#way-raw:checked) .rows tr:not(.kind-line,.head,.fold){display:none}
.battle{display:grid;grid-template-columns:200px minmax(0,1fr);gap:28px;margin-top:14px}.turns{position:sticky;top:66px;align-self:start;max-height:calc(100vh - 80px);overflow:auto}
.turns a{display:block;padding:6px 10px;border-radius:7px;color:var(--fg)}.turns a:hover{background:var(--panel);text-decoration:none}.turns small{display:block;color:var(--mute)}
.turn{border-bottom:1px solid var(--line);padding:4px 0 14px;scroll-margin-top:60px}.turn>summary h2{display:inline-block;margin:10px 0 4px}h3{font-size:15px;margin:14px 0 4px}
.words ul{list-style:none;margin:0;padding:0}.words li{padding:2px 0 2px 40px;position:relative}.words li>a{position:absolute;left:0;width:30px;text-align:right;font:12px/1.9 var(--mono);color:var(--mute)}
.rows .head th{padding:3px 8px;border-bottom:1px solid var(--line);vertical-align:top}.rows .head .differs::before{content:none}
.was{background:color-mix(in srgb,var(--warn) 18%,var(--bg))}.now{background:var(--badbg)}.gap{background:repeating-linear-gradient(135deg,var(--panel) 0 6px,transparent 6px 12px)}mark{background:none;color:inherit;font-weight:700;text-decoration:underline;text-underline-offset:3px}
.fold button{width:100%;background:var(--panel);border:0;color:var(--mute);min-height:30px}body:not(:has(#way-raw:checked)) .fold,.rows.whole .fold{display:none}body:has(#way-raw:checked) .rows:not(.whole) .far{display:none}
.full section{scroll-margin-top:60px}.rows{width:100%;min-width:640px;table-layout:fixed}.rows col.n{width:40px}.rows td{padding:3px 8px;vertical-align:top;border-bottom:1px solid var(--line);overflow-wrap:anywhere;font-size:14px}.rows td.n{padding:3px 4px;color:var(--mute);font:12px/1.8 var(--mono);text-align:right}.rows tr{scroll-margin-top:120px}tr:target{background:var(--panel)}.words .first{background:var(--badbg)}.words p.first{margin:0}.rows tr.first{outline:2px solid var(--bad);outline-offset:-1px}
.line,.id{font-family:var(--mono);font-size:13px}.quiet td{color:var(--mute)}
.tag{display:inline-block;font:600 12px/1.6 system-ui;padding:0 6px;border-radius:4px;background:var(--panel);color:var(--mute);margin-right:6px}.tag.effect,.tag.named{color:var(--link)}.tag.damage,.tag.accuracy,.tag.speed,.tag.order{color:var(--warn)}.tag.roll{color:var(--fg)}.tag.engine{color:var(--good)}
table.calc{margin:4px 0 8px;font-size:13px}table.calc th,table.calc td{padding:2px 10px;border-bottom:1px solid var(--line);text-align:left;font-weight:normal}table.calc th{font-family:var(--mono)}
.rows pre{max-height:320px;overflow:auto;font-size:12px}
details.setup{border:1px solid var(--line);border-radius:8px;margin:0 0 12px;padding:9px 14px}b.bad{color:var(--bad)}
div.pokemon{display:flex;flex-wrap:wrap;gap:12px;margin-top:8px}table.pokemon{font-size:13px}table.pokemon caption{text-align:left;font-weight:600;padding:2px 6px}
table.pokemon th,table.pokemon td{padding:1px 8px;border-bottom:1px solid var(--line);text-align:left;font-weight:normal}table.pokemon td{font-family:var(--mono)}
table.pokemon tr.diff td,table.pokemon tr.diff th{background:var(--badbg);color:var(--bad);font-weight:600}
body.hide-roll .kind-roll,body.hide-named .kind-named,body.hide-effect .kind-effect,body.hide-damage .kind-damage,body.hide-accuracy .kind-accuracy,body.hide-speed .kind-speed,body.hide-order .kind-order,body.hide-draws .kind-draws,body.hide-engine .kind-engine{display:none}
@media(max-width:760px){.battle{grid-template-columns:minmax(0,1fr);gap:6px}.turns{position:static;display:flex;max-height:none}.turns a{flex:none;max-width:200px}}
";

const SCRIPT: &str = include_str!("../scripts/battle.js");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::Outcome;
    use crate::compare::{self, tests::perfect};
    use crate::verdict::tests::line_differs;
    use crate::view::tests::{
        traced, view, view_differing_at_accuracy, view_with_a_different_speed,
    };
    use crate::view::{About, build};

    #[test]
    fn a_setup_difference_opens_the_section_and_marks_the_row() {
        let page = html(&view_with_a_different_speed(), &Around::default());
        assert!(page.contains("<details class=\"setup\" open>"));
        assert!(page.contains("<b class=\"bad\">1 difference</b>"));
        assert_eq!(page.matches("<tr class=\"diff\"><th>spe</th>").count(), 1);
    }

    /// Puts `text` in place of each piece of text in a view, wherever it still makes a
    /// view with it there, and counts how many it replaced.
    fn replace_text(whole: &mut serde_json::Value, at: &str, text: &str) -> usize {
        use serde_json::Value;
        let inside: Vec<String> = match whole.pointer(at).unwrap() {
            Value::Object(map) => map.keys().cloned().collect(),
            Value::Array(list) => (0..list.len()).map(|i| i.to_string()).collect(),
            Value::String(_) => {
                let before = whole.pointer(at).unwrap().clone();
                *whole.pointer_mut(at).unwrap() = text.into();
                if serde_json::from_value::<View>(whole.clone()).is_ok() {
                    return 1;
                }
                *whole.pointer_mut(at).unwrap() = before;
                return 0;
            }
            _ => return 0,
        };
        let key = |key: &str| key.replace('~', "~0").replace('/', "~1");
        inside
            .iter()
            .map(|k| replace_text(whole, &format!("{at}/{}", key(k)), text))
            .sum()
    }

    #[test]
    fn no_text_in_a_view_can_add_to_the_page() {
        // A pull request decides what a view says, and `main` publishes the page.
        let mut view = view_with_a_different_speed();
        // Checking every replacement reads the whole view again, so keep it short.
        view.steps.drain(..view.steps.len() - 1);
        // With a stack trace, which only the roll that differs has.
        view.steps[0].rows = view_differing_at_accuracy().steps[2].rows.clone();
        let mut json = serde_json::to_value(&view).unwrap();
        let replaced = replace_text(&mut json, "", "\"'><img src=x>");
        assert!(replaced > 100, "{replaced}");
        let view = serde_json::from_value(json).unwrap();
        let page = html(&view, &Around::default());
        assert!(page.contains("&quot;&#39;&gt;&lt;img src=x&gt;"));
        assert!(page.contains("Showdown's stack trace</span></summary><pre>at &quot;"));
        assert!(!page.contains("<img") && !page.contains("\"'>"));
    }

    #[test]
    fn a_step_stopped_partway_has_the_engines_trace_where_it_stopped() {
        let mut view = view();
        view.steps[1] = crate::view::engine_side::tests::stopped_at_intimidate();
        let stopped = view.steps[1].engine_log().unwrap().len();
        let page = html(&view, &Around::default());
        assert!(page.contains("stopped partway, with its log and trace up to there"));
        let place = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}"));
        let handler = place("ability:intimidate (p1b) onStart");
        assert!(place(&format!("id=\"{}\"", line_id(1, stopped))) < handler);
        assert!(handler < place(&format!("id=\"{}\"", line_id(1, stopped + 1))));
    }

    #[test]
    fn the_page_has_every_turn_in_words_and_in_full() {
        let view = view();
        let around = Around {
            subjects: vec!["<a href=\"effects/item-lifeorb.html\">Life Orb</a>".to_owned()],
            next: Some("next.html".to_owned()),
            ..Around::default()
        };
        let page = html(&view, &around);
        for index in 0..view.steps.len() {
            assert!(page.contains(&format!("<section id=\"step-{index}\">")));
        }
        assert!(page.contains("<b>Written to test:</b> <a href=\"effects/item-lifeorb.html\">"));
        assert!(!page.contains("Other effects"));
        assert!(page.contains("<a href=\"next.html\">Next →</a>") && !page.contains("Previous"));
        assert!(page.contains("kind-damage"));
        assert!(page.contains("Engine: <span class=\"differs\">stopped here"));
        assert!(page.contains("Engine: <span class=\"mute\">the same as Showdown"));
        assert!(page.contains(
            "<details class=\"setup\"><summary><b>Before the battle:</b> the engine has the same"
        ));
        // The setup is folded, and the rest open.
        assert!(page.contains("id=\"turn-0\"><summary>") && page.contains("id=\"turn-1\" open>"));
        // Each line in words links to itself in full.
        for link in page.split("<li><a href=\"#").skip(1) {
            let id = link.split('"').next().unwrap();
            assert_eq!(page.matches(&format!("id=\"{id}\"")).count(), 1, "{id}");
        }
        assert!(!STYLE.contains("http") && !SCRIPT.contains("http"));
        // `example` is at the top, beside the list.
        assert!(page.contains("<a href=\"battles.html\">Battles</a>"));
    }

    #[test]
    fn a_difference_is_linked_to_and_marked() {
        let mut view = view();
        for step in &mut view.steps {
            step.engine = EngineStep::NotReached;
        }
        view.steps[0].engine = EngineStep::Stopped {
            log: None,
            partway: false,
        };
        view.verdict = line_differs(0, 1, "a", "b");
        let page = html(&view, &Around::default());
        assert!(page.contains("<a href=\"#s0-l1\">Go to the first difference</a>"));
        assert!(page.contains("<span class=\"differs\"></span>Setup"));
        assert!(page.contains("id=\"turn-0\" open>"));
    }

    #[test]
    fn a_differing_line_is_marked_in_words_and_in_full() {
        let mut view = view();
        let last = view.steps.len() - 1;
        let line = turns(&view).last().unwrap().parts[0].lines[0].number;
        for step in &mut view.steps {
            step.engine = EngineStep::Played;
        }
        view.steps[last].engine = EngineStep::Stopped {
            log: None,
            partway: false,
        };
        view.verdict = line_differs(last, line, "a", "b");
        let page = html(&view, &Around::default());
        let id = line_id(last, line);
        assert!(page.contains(&format!("<a href=\"#{id}\">Go to the first difference</a>")));
        assert!(page.contains(&format!("<li class=\"first\"><a href=\"#{id}\">")));
        assert!(page.contains(&format!("<tr class=\"kind-line first\" id=\"{id}\">")));
        // A line Showdown doesn't have can't be linked to, so its step is.
        view.verdict = line_differs(last, 999, "a", "b");
        let page = html(&view, &Around::default());
        assert!(page.contains(&format!("<a href=\"#step-{last}\">Go to the first")));
        // A view can come from a pull request, so its step may not be there either.
        view.verdict = line_differs(999, 1, "a", "b");
        let page = html(&view, &Around::default());
        assert!(page.contains(&format!("<a href=\"#step-{last}\">Go to the first")));
    }

    /// The whole way from comparing a step to the page, as `check` and `parity views` do it.
    #[test]
    fn what_the_checker_finds_is_what_the_page_links_to() {
        let (scenario, recording, trace) = traced();
        let last = recording.steps.len() - 1;
        let expected = &recording.steps[last];
        let mut played = perfect(expected);
        let at = expected.log.iter().position(|l| l.contains("-damage"));
        let at = at.unwrap();
        played.log[at] = "|-miss|p1a: Garchomp".to_owned();
        let difference = compare::step(last, expected, &played).unwrap();
        let outcome = Outcome {
            verdict: Verdict::Mismatch(Mismatch::Difference(difference)),
            lines: 0,
            of_lines: 1,
            steps: last,
            step: Some(last),
            engine_log: Some(played.log),
            engine_partway: false,
        };
        let about = About {
            name: "example",
            outcome: &outcome,
            engine: &[],
        };
        let view = build(&about, &scenario, &recording, &trace).unwrap();
        // CI saves the view, and draws it on another machine.
        let view = serde_json::from_str(&serde_json::to_string(&view).unwrap()).unwrap();
        let page = html(&view, &Around::default());
        let id = line_id(last, at + 1);
        assert!(page.contains(&format!("<a href=\"#{id}\">Go to the first difference</a>")));
        assert!(page.contains(&format!("<tr class=\"kind-line first\" id=\"{id}\">")));
        assert!(page.contains("<b>Engine:</b> <code>|-miss|p1a: Garchomp</code>"));
    }

    /// The example, with the engine finishing its last step with another log.
    fn view_that_differs(change: impl Fn(&mut Vec<String>)) -> (View, usize) {
        let mut view = view();
        let last = view.steps.len() - 1;
        for step in &mut view.steps {
            step.engine = EngineStep::Played;
        }
        let rows = view.steps[last].rows.iter();
        let mut log: Vec<_> = rows
            .filter_map(|row| match row {
                Row::Line { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        change(&mut log);
        view.steps[last].engine = EngineStep::Stopped {
            log: Some(log),
            partway: false,
        };
        view.verdict = line_differs(last, 2, "a", "b");
        (view, last)
    }

    #[test]
    fn the_engines_lines_are_beside_showdowns() {
        // A step it played the same has the same lines on both sides.
        let (view, last) = view_that_differs(|log| log[1] = "|<changed>".to_owned());
        let page = html(&view, &Around::default());
        let step = |n: usize| {
            let start = page.find(&format!("<section id=\"step-{n}\">")).unwrap();
            let rest = &page[start..];
            &rest[..rest.find("</section>").unwrap()]
        };
        let Some(Row::Line { text, .. }) = view.steps[0]
            .rows
            .iter()
            .find(|row| matches!(row, Row::Line { .. }))
        else {
            panic!("the first step has a line");
        };
        let cell = format!("<td class=\"line\">{}</td>", escape(text));
        assert_eq!(step(0).matches(&cell).count(), 2);
        assert!(!step(0).contains("class=\"fold\""));
        // The one that differs has what differs marked, and the rest folded.
        assert!(step(last).contains("class=\"line was\">|<mark>"));
        assert!(step(last).contains("class=\"line now\">|<mark>&lt;changed&gt;</mark></td>"));
        assert!(step(last).contains("lines the same</button>"));
        assert!(page.contains("<b>Engine:</b> <code>|&lt;changed&gt;</code>"));
    }

    #[test]
    fn the_engines_trace_is_on_its_side_above_the_line_that_follows_it() {
        let page = html(&view(), &Around::default());
        let start = page.find("<section id=\"step-1\">").unwrap();
        let step = &page[start..];
        let handler = step
            .find("<span class=\"tag engine\">handler</span>ability:intimidate (p1b) onStart")
            .unwrap_or_else(|| panic!("{step}"));
        let line = step.find("|-ability|").unwrap();
        assert!(handler < line);
        // In the engine's column, the last of the four.
        let row_start = step[..handler].rfind("<tr").unwrap();
        assert!(step[row_start..handler].ends_with("<td></td><td class=\"n\"></td><td>"));
        assert!(page.contains("data-kind=\"engine\""));
    }

    #[test]
    fn the_engines_orders_and_ties_hide_with_showdowns() {
        use crate::engine_events::{EngineEvent, OrderEntry};
        let mut view = view();
        let name = "t0:switch-in:effect-order".parse().unwrap();
        let entry = |who: &str| OrderEntry {
            who: who.to_owned(),
            what: Some("ability:intimidate".to_owned()),
            priority: Some(0),
            fraction: None,
            speed: Some(50),
            sub_order: Some(7),
        };
        view.steps[1].engine_trace.extend([
            EngineEvent::Tie {
                at: 0,
                name,
                tied: vec![vec!["p1a".to_owned(), "p2a".to_owned()]],
                rolled: true,
            },
            EngineEvent::Order {
                at: 0,
                name,
                entries: vec![entry("p2a"), entry("p1a")],
            },
        ]);
        let page = html(&view, &Around::default());
        assert!(page.contains(
            "<tr class=\"kind-engine kind-named\"><td class=\"n\"></td><td></td><td class=\"n\"></td><td>\
             <span class=\"tag engine\">tie</span>t0:switch-in:effect-order: p1a, p2a</td></tr>"
        ));
        assert!(page.contains(
            "<span class=\"tag engine\">order</span>t0:switch-in:effect-order: \
             p2a ability:intimidate (priority 0, speed 50, sub-order 7) → \
             p1a ability:intimidate (priority 0, speed 50, sub-order 7)</td></tr>"
        ));
        assert!(page.contains("<tr class=\"kind-engine kind-order\">"));
    }

    #[test]
    fn a_line_only_one_side_has_leaves_a_gap() {
        let (view, last) = view_that_differs(|log| {
            log.remove(1);
            log.push("|extra".to_owned());
        });
        let page = html(&view, &Around::default());
        assert_eq!(page.matches("<td class=\"gap\"></td>").count(), 2);
        assert!(page.contains("class=\"line now\">"));
        // Nothing is lost: every line still has its row.
        let lines = view.steps[last].rows.iter();
        let count = lines.filter(|row| matches!(row, Row::Line { .. })).count();
        assert!(page.contains(&format!("id=\"{}\"", line_id(last, count))));
    }
}
