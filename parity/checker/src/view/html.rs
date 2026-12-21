//! A view as a web page.
//!
//! It's in the frame every page shares (`frame.rs`). Opened by itself, from disk or a CI
//! artifact, everything but the search box and the links to other pages works. Steps fold
//! away, and checkboxes hide kinds of row. Those need the page's small script; folding works
//! without it. Everything from the recording is escaped, since a log line can hold any text.

use std::fmt::Write;

use super::{
    EngineStep, Row, Setup, StepView, View, draws, effect_did, holder, modifier, roll_value,
};
use crate::exercised::EffectsIn;
use crate::frame::{Page, Section, escape, trail};
use crate::trace::{DamageStep, DamageTrace};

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

/// Battles with this many steps or fewer have them all open.
const OPEN_UP_TO: usize = 6;

/// The view as a page.
#[must_use]
pub fn html(view: &View, around: &Around) -> String {
    let open = view.steps.len() <= OPEN_UP_TO;
    let top = "../".repeat(view.name.matches('/').count());
    let mut parts = vec![format!("<a href=\"{top}battles.html\">Battles</a>")];
    parts.extend(view.name.split('/').map(escape));
    let trail = trail(&parts, around.previous.as_deref(), around.next.as_deref());
    let mut steps = String::new();
    for (index, step) in view.steps.iter().enumerate() {
        step_html(&mut steps, index, step, open);
    }
    let patch = view.patch.as_deref().unwrap_or("newest");
    let commit: String = view.showdown.chars().take(7).collect();
    let detail = view
        .detail
        .as_ref()
        .map(|detail| format!("<pre>{}</pre>", escape(detail)))
        .unwrap_or_default();
    let filters = [
        ("roll", "rolls"),
        ("named", "ties and targets"),
        ("effect", "effects"),
        ("damage", "damage"),
        ("order", "move order"),
        ("draws", "Showdown's draws for ties and targets"),
    ]
    .iter()
    .fold(String::new(), |mut out, (kind, label)| {
        let _ = write!(
            out,
            "<label><input type=\"checkbox\" checked data-kind=\"{kind}\"> {label}</label>"
        );
        out
    });
    let mut effects = String::new();
    for (title, links) in [
        ("Written to test", &around.subjects),
        ("Other effects that ran", &around.others),
    ] {
        if !links.is_empty() {
            let _ = write!(effects, "<p><b>{title}:</b> {}</p>", links.join(", "));
        }
    }
    let body = format!(
        "{trail}<h1>{name}</h1>
<p class=\"mute\">{about}<br>Regulation {regulation}, patch {patch}, Showdown <code>{commit}</code></p>
<div class=\"verdict\"><b>Engine:</b> {verdict}{detail}</div>
{setup}
{effects}
<div class=\"bar\"><span>Show:</span>{filters}</div>
{steps}",
        name = escape(&view.name),
        about = escape(&view.about),
        regulation = escape(&view.regulation),
        patch = escape(patch),
        commit = escape(&commit),
        verdict = escape(&view.verdict),
        setup = setup_html(&view.setup),
    );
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

fn step_html(out: &mut String, index: usize, step: &StepView, open: bool) {
    let choices: Vec<_> = [("p1", &step.choices.p1), ("p2", &step.choices.p2)]
        .iter()
        .filter_map(|(side, choice)| choice.as_ref().map(|c| format!("{side}: {c}")))
        .collect();
    let choices = if choices.is_empty() {
        "the battle starts".to_owned()
    } else {
        choices.join(" · ")
    };
    let (pill, engine_class) = match step.engine {
        EngineStep::Played => ("", "played"),
        EngineStep::Stopped { .. } => (
            "<span class=\"pill bad\">engine stopped here</span>",
            "stopped",
        ),
        EngineStep::NotReached => (
            "<span class=\"pill\">engine didn't get here</span>",
            "unreached",
        ),
    };
    let _ = write!(
        out,
        "<details class=\"step\"{}><summary><b>Step {index}</b>, turn {} \
         <span class=\"choices\">{}</span> {pill}</summary><table>\
         <colgroup><col class=\"n\"><col><col class=\"engine\"></colgroup>\
         <tr class=\"head\"><td></td><th>Showdown</th><th>Engine</th></tr>",
        if open { " open" } else { "" },
        step.turn,
        escape(&choices)
    );
    let quiet = usize::from(step.quiet > 0);
    let engine = format!(
        "<td class=\"engine {engine_class}\" rowspan=\"{}\">{}</td>",
        step.rows.len() + quiet,
        escape(&step.engine.describe())
    );
    for (i, row) in step.rows.iter().enumerate() {
        let (kind, number, cell) = row_html(row);
        // The engine's column is one cell beside every row, until it can play a step.
        let engine = if i == 0 { engine.as_str() } else { "" };
        let _ = write!(
            out,
            "<tr class=\"kind-{kind}\"><td class=\"n\">{number}</td><td>{cell}</td>{engine}</tr>"
        );
    }
    if step.quiet > 0 {
        let _ = write!(
            out,
            "<tr class=\"quiet\"><td></td><td>and {} effects that changed nothing</td></tr>",
            step.quiet
        );
    }
    out.push_str("</table></details>\n");
}

/// A row's kind, for hiding it, its line number, if it's a line of the log, and its
/// cell.
fn row_html(row: &Row) -> (&'static str, String, String) {
    match row {
        Row::Line { number, text } => (
            "line",
            number.to_string(),
            format!("<span class=\"line\">{}</span>", escape(text)),
        ),
        Row::Roll {
            number,
            possible,
            drawn,
            result,
        } => (
            "roll",
            String::new(),
            format!(
                "{}roll {number}: 1 of {possible} → <b>{result}</b> <span class=\"mute\">{drawn}</span>",
                tag("roll", "roll")
            ),
        ),
        Row::Draws { ties, targets } => (
            "draws",
            String::new(),
            format!("{}{}", tag("draws", "draws"), draws(*ties, *targets)),
        ),
        Row::Named { id, value } => (
            "named",
            String::new(),
            format!(
                "{}<span class=\"id\">{}</span> = {}",
                tag("named", "tie"),
                escape(&id.to_string()),
                escape(&roll_value(value))
            ),
        ),
        Row::Unnamed { event, order } => (
            "named",
            String::new(),
            format!(
                "{}no name, in {}: {}",
                tag("named", "tie?"),
                escape(event),
                escape(&order.join(", "))
            ),
        ),
        Row::Effect { trace } => (
            "effect",
            String::new(),
            format!(
                "{}{} ({}) on {}: {}",
                tag("effect", "effect"),
                escape(&trace.effect),
                escape(holder(trace)),
                escape(&trace.event),
                escape(&effect_did(trace))
            ),
        ),
        Row::Order { actions } => {
            let order: Vec<_> = actions
                .iter()
                .map(|a| {
                    format!(
                        "{} {} <span class=\"mute\">(priority {}, speed {})</span>",
                        escape(&a.who),
                        escape(&a.move_id),
                        a.priority,
                        a.speed
                    )
                })
                .collect();
            (
                "order",
                String::new(),
                format!("{}{}", tag("order", "order"), order.join(" → ")),
            )
        }
        Row::Damage { trace } => ("damage", String::new(), damage_html(trace)),
        Row::Requests { requests } => (
            "requests",
            String::new(),
            folded("requests", "Requests", requests),
        ),
        Row::State { state } => ("state", String::new(), folded("state", "State", state)),
    }
}

fn damage_html(trace: &DamageTrace) -> String {
    let steps: String = trace.steps.iter().map(damage_step_html).collect();
    format!(
        "<details><summary>{}{}</summary><table class=\"calc\">{steps}</table></details>",
        tag("damage", "damage"),
        escape(&super::text::summary(trace))
    )
}

fn damage_step_html(step: &DamageStep) -> String {
    let from = step.from.map(|f| format!("{f} → ")).unwrap_or_default();
    let mut how = Vec::new();
    if let Some(m) = step.modifier {
        how.push(format!("×{}", modifier(m)));
    }
    if let Some(stage) = step.stage {
        how.push(format!("stage {stage:+}"));
    }
    let effects: Vec<_> = step
        .effects
        .iter()
        .map(|e| format!("{} ({}): {}", e.effect, holder(e), effect_did(e)))
        .collect();
    format!(
        "<tr><th>{}</th><td>{}<b>{}</b></td><td class=\"mute\">{}</td><td class=\"mute\">{}</td></tr>",
        escape(&step.name),
        escape(&from),
        escape(&step.to.to_string()),
        escape(&how.join(", ")),
        escape(&effects.join("; "))
    )
}

fn folded<T: serde::Serialize>(kind: &str, label: &str, value: &T) -> String {
    let json = serde_json::to_string_pretty(value).unwrap_or_default();
    format!(
        "<details><summary>{}</summary><pre>{}</pre></details>",
        tag(kind, label),
        escape(&json)
    )
}

fn tag(kind: &str, label: &str) -> String {
    format!("<span class=\"tag {kind}\">{label}</span>")
}

const STYLE: &str = "
.verdict{border:1px solid var(--line);border-left:4px solid var(--mute);padding:8px 12px;margin:0 0 12px;border-radius:6px}
.verdict pre{margin:6px 0 0;font-size:12.5px;white-space:pre-wrap}
.bar{position:sticky;top:0;background:var(--bg);padding:8px 0;border-bottom:1px solid var(--line);z-index:1;display:flex;gap:14px;flex-wrap:wrap;font-size:13px}.bar input{min-height:0}
details.step{border:1px solid var(--line);border-radius:8px;margin:10px 0;overflow:hidden}
details.step>summary{padding:8px 12px;cursor:pointer;background:var(--panel)}
.choices{font-family:var(--mono);font-size:12.5px;color:var(--mute);margin-left:8px}
details.step table{width:100%;border-collapse:collapse;table-layout:fixed}
details.step col.n{width:36px}details.step col.engine{width:30%}
tr.head td,tr.head th{text-align:left;font-size:12px;color:var(--mute);font-weight:600;padding:4px 8px;border-bottom:1px solid var(--line)}
td.engine{vertical-align:top;border-left:1px solid var(--line);color:var(--mute);font-size:13px;padding:8px 12px}
td.engine.stopped{color:var(--bad);font-weight:600;background:var(--badbg);white-space:pre-wrap}td.engine.unreached{font-style:italic}
.pill{font-size:11.5px;padding:1px 8px;border-radius:10px;background:var(--panel);color:var(--mute);margin-left:6px}.pill.bad{background:var(--badbg);color:var(--bad)}
details.step td{padding:2px 8px;vertical-align:top;border-bottom:1px solid var(--line);overflow-wrap:anywhere;font-size:13px}
td.n{color:var(--mute);font:11px var(--mono);text-align:right}
.line,.id{font-family:var(--mono)}.line{font-size:12.5px}.id{font-size:12px}.mute,.quiet td{color:var(--mute)}
.tag{display:inline-block;font:600 10.5px/1.6 system-ui;text-transform:uppercase;letter-spacing:.03em;padding:0 6px;border-radius:4px;background:var(--panel);color:var(--mute);margin-right:6px}
.tag.effect,.tag.named{color:var(--link)}.tag.damage,.tag.order{color:var(--warn)}.tag.roll{color:var(--fg)}
table.calc{border-collapse:collapse;margin:4px 0 8px;font-size:12.5px;width:auto}
table.calc th,table.calc td{padding:2px 10px;border-bottom:1px solid var(--line);text-align:left;font-weight:normal}
table.calc th{color:var(--mute);font-family:var(--mono)}
pre{font-size:11.5px;max-height:320px;overflow:auto}
details.setup{border:1px solid var(--line);border-radius:8px;margin:0 0 12px;padding:8px 12px}
details.setup summary{cursor:pointer}.bad{color:var(--bad)}
div.pokemon{display:flex;flex-wrap:wrap;gap:12px;margin-top:8px}
table.pokemon{border-collapse:collapse;font-size:12.5px}table.pokemon caption{text-align:left;font-weight:600;padding:2px 6px}
table.pokemon th,table.pokemon td{padding:1px 8px;border-bottom:1px solid var(--line);text-align:left;font-weight:normal}
table.pokemon th{color:var(--mute)}table.pokemon td{font-family:var(--mono)}
table.pokemon tr.diff td,table.pokemon tr.diff th{background:var(--badbg);color:var(--bad);font-weight:600}
body.hide-roll .kind-roll,body.hide-named .kind-named,body.hide-effect .kind-effect,body.hide-damage .kind-damage,body.hide-order .kind-order,body.hide-draws .kind-draws{display:none}
";

const SCRIPT: &str = "for(const c of document.querySelectorAll('.bar input'))c.onchange=()=>document.body.classList.toggle('hide-'+c.dataset.kind,!c.checked)";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::{view, view_with_a_different_speed};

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
        let mut json = serde_json::to_value(&view).unwrap();
        let replaced = replace_text(&mut json, "", "\"'><img src=x>");
        assert!(replaced > 100, "{replaced}");
        let view = serde_json::from_value(json).unwrap();
        let page = html(&view, &Around::default());
        assert!(page.contains("&quot;&#39;&gt;&lt;img src=x&gt;"));
        assert!(!page.contains("<img") && !page.contains("\"'>"));
    }

    #[test]
    fn the_page_has_every_step_and_nothing_from_elsewhere() {
        let view = view();
        let around = Around {
            subjects: vec!["<a href=\"effects/item-lifeorb.html\">Life Orb</a>".to_owned()],
            next: Some("next.html".to_owned()),
            ..Around::default()
        };
        let page = html(&view, &around);
        assert!(page.starts_with("<!DOCTYPE html>"));
        assert_eq!(
            page.matches("<details class=\"step\" open>").count(),
            view.steps.len()
        );
        assert!(page.contains("kind-damage"));
        assert!(page.contains("<th>Engine</th>"));
        assert!(page.contains("engine stopped here"));
        assert!(page.contains("not reached: it stopped at an earlier step"));
        assert!(page.contains(
            "<details class=\"setup\"><summary><b>Before the battle:</b> the engine has the same"
        ));
        assert!(!STYLE.contains("http") && !SCRIPT.contains("http"));
        assert!(page.contains("<a href=\"next.html\">Next →</a>") && !page.contains("Previous"));
        assert!(page.contains("<b>Written to test:</b> <a href=\"effects/item-lifeorb.html\">"));
        assert!(!page.contains("Other effects"));
        // `example` is at the top, beside the list.
        assert!(page.contains("<a href=\"battles.html\">Battles</a>"));
    }
}
