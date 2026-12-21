//! A view as a web page.
//!
//! The page is one file with nothing loaded from elsewhere, so it can be opened from
//! disk or from a CI artifact. It links to the index of views, in the folder above
//! the views, and to the repo. Steps fold away, and checkboxes hide kinds of row. Those
//! need the page's small script; folding works without it. Everything from the
//! recording is escaped, since a log line can hold any text.

use std::fmt::Write;

use super::{
    EngineStep, Row, Setup, StepView, View, draws, effect_did, holder, modifier, roll_value,
};
use crate::trace::{DamageStep, DamageTrace};

/// Where the code is, for the pages to link to.
pub const REPO: &str = "https://github.com/kguinto/ps-engine";

/// What to show.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Open every step, rather than only those of a short battle.
    pub all: bool,
}

/// Battles with this many steps or fewer have them all open.
const OPEN_UP_TO: usize = 6;

/// The view as a page. `effects` are those whose code Showdown ran in the battle, if
/// that's known. They link to the coverage page, beside the index.
#[must_use]
pub fn html(view: &View, effects: &[&str], options: Options) -> String {
    let open = options.all || view.steps.len() <= OPEN_UP_TO;
    let mut body = String::new();
    for (index, step) in view.steps.iter().enumerate() {
        step_html(&mut body, index, step, open);
    }
    let top = "../".repeat(view.name.matches('/').count());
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
    format!(
        "<!DOCTYPE html>
<html lang=\"en\"><head><meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>{name}: parity view</title>
<style>{STYLE}</style></head><body>
<p class=\"back\"><a href=\"{index}index.html\">All views</a> · <a href=\"{REPO}\">GitHub</a></p>
<h1>{name}</h1>
<p class=\"meta\">{about}<br>Regulation {regulation}, patch {patch}, Showdown <code>{commit}</code></p>
<div class=\"verdict\"><b>Engine:</b> {verdict}{detail}</div>
{setup}
{effects}
<div class=\"bar\"><span>Show:</span>{filters}</div>
{body}
<script>{SCRIPT}</script>
</body></html>
",
        name = escape(&view.name),
        index = top,
        about = escape(&view.about),
        regulation = escape(&view.regulation),
        patch = escape(patch),
        commit = escape(&commit),
        verdict = escape(&view.verdict),
        setup = setup_html(&view.setup),
        effects = effects_html(effects, &top),
    )
}

/// The effects whose code ran. An effect can run and change nothing, so
/// there are more than the steps show.
fn effects_html(effects: &[&str], top: &str) -> String {
    if effects.is_empty() {
        return String::new();
    }
    let links: Vec<_> = effects
        .iter()
        .map(|name| {
            let name = escape(name);
            format!(
                "<a href=\"{top}{}#{name}\">{name}</a>",
                crate::coverage_page::FILE
            )
        })
        .collect();
    format!(
        "<p class=\"effects\"><b>Effects whose code ran:</b> {}</p>",
        links.join(", ")
    )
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

/// Text made safe to put in a page.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const STYLE: &str = "
:root{--bg:#fff;--fg:#1d1d1f;--mute:#6e6e73;--line:#e5e5ea;--tag:#f2f2f7;--mono:ui-monospace,SFMono-Regular,Menlo,monospace}
@media (prefers-color-scheme:dark){:root{--bg:#1c1c1e;--fg:#f2f2f7;--mute:#98989d;--line:#38383a;--tag:#2c2c2e}}
body{font:14px/1.45 system-ui,sans-serif;background:var(--bg);color:var(--fg);margin:0;padding:20px 24px 80px}
h1{font-size:20px;margin:0 0 4px}.back{margin:0 0 8px;font-size:13px}.effects{margin:0 0 12px}.back a,.effects a{color:#0a66d8;text-decoration:none}.meta{color:var(--mute);margin:0 0 12px}code,.line,.id,pre{font-family:var(--mono)}
.verdict{border:1px solid var(--line);border-left:4px solid var(--mute);padding:8px 12px;margin:0 0 12px;border-radius:6px}
.verdict pre{margin:6px 0 0;font-size:12.5px;white-space:pre-wrap}
.bar{position:sticky;top:0;background:var(--bg);padding:8px 0;border-bottom:1px solid var(--line);z-index:1;display:flex;gap:14px;flex-wrap:wrap;font-size:13px}
details.step{border:1px solid var(--line);border-radius:8px;margin:10px 0;overflow:hidden}
details.step>summary{padding:8px 12px;cursor:pointer;background:var(--tag)}
.choices{font-family:var(--mono);font-size:12.5px;color:var(--mute);margin-left:8px}
details.step table{width:100%;border-collapse:collapse;table-layout:fixed}
details.step col.n{width:36px}details.step col.engine{width:30%}
tr.head td,tr.head th{text-align:left;font-size:12px;color:var(--mute);font-weight:600;padding:4px 8px;border-bottom:1px solid var(--line)}
td.engine{vertical-align:top;border-left:1px solid var(--line);color:var(--mute);font-size:13px;padding:8px 12px}
td.engine.stopped{color:#d70015;font-weight:600;background:rgba(215,0,21,.06);white-space:pre-wrap}td.engine.unreached{font-style:italic}
.pill{font-size:11.5px;padding:1px 8px;border-radius:10px;background:var(--tag);color:var(--mute);margin-left:6px}.pill.bad{background:rgba(215,0,21,.12);color:#d70015}
details.step td{padding:2px 8px;vertical-align:top;border-bottom:1px solid var(--line);overflow-wrap:anywhere;font-size:13px}
td.n{color:var(--mute);font:11px var(--mono);text-align:right}
.line{font-size:12.5px}.id{font-size:12px}.mute,.quiet td{color:var(--mute)}
.tag{display:inline-block;font:600 10.5px/1.6 system-ui;text-transform:uppercase;letter-spacing:.03em;padding:0 6px;border-radius:4px;background:var(--tag);color:var(--mute);margin-right:6px}
.tag.roll{color:#0a84ff}.tag.named{color:#bf5af2}.tag.effect{color:#30b0c7}.tag.damage{color:#ff9f0a}.tag.order{color:#5e9ed6}
table.calc{border-collapse:collapse;margin:4px 0 8px;font-size:12.5px;width:auto}
table.calc th,table.calc td{padding:2px 10px;border-bottom:1px solid var(--line);text-align:left;font-weight:normal}
table.calc th{color:var(--mute);font-family:var(--mono)}
pre{font-size:11.5px;max-height:320px;overflow:auto}
details.setup{border:1px solid var(--line);border-radius:8px;margin:0 0 12px;padding:8px 12px}
details.setup summary{cursor:pointer}.bad{color:#d70015}
div.pokemon{display:flex;flex-wrap:wrap;gap:12px;margin-top:8px}
table.pokemon{border-collapse:collapse;font-size:12.5px}table.pokemon caption{text-align:left;font-weight:600;padding:2px 6px}
table.pokemon th,table.pokemon td{padding:1px 8px;border-bottom:1px solid var(--line);text-align:left;font-weight:normal}
table.pokemon th{color:var(--mute)}table.pokemon td{font-family:var(--mono)}
table.pokemon tr.diff td,table.pokemon tr.diff th{background:#ffe5e7;color:#d70015;font-weight:600}
body.hide-roll .kind-roll,body.hide-named .kind-named,body.hide-effect .kind-effect,body.hide-damage .kind-damage,body.hide-order .kind-order,body.hide-draws .kind-draws{display:none}
";

const SCRIPT: &str = "for(const c of document.querySelectorAll('.bar input'))c.onchange=()=>document.body.classList.toggle('hide-'+c.dataset.kind,!c.checked)";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::{view, view_with_a_different_speed};

    #[test]
    fn a_setup_difference_opens_the_section_and_marks_the_row() {
        let page = html(&view_with_a_different_speed(), &[], Options::default());
        assert!(page.contains("<details class=\"setup\" open>"));
        assert!(page.contains("<b class=\"bad\">1 difference</b>"));
        assert_eq!(page.matches("<tr class=\"diff\"><th>spe</th>").count(), 1);
    }

    #[test]
    fn text_from_the_recording_is_escaped() {
        assert_eq!(
            escape("|-message|<b>\"x\" & 'y'</b>"),
            "|-message|&lt;b&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/b&gt;"
        );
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
        let page = html(&view, &["\"'><img src=x>"], Options { all: true });
        assert!(page.contains("&quot;&#39;&gt;&lt;img src=x&gt;"));
        assert!(!page.contains("<img") && !page.contains("\"'>"));
    }

    #[test]
    fn the_page_has_every_step_and_nothing_from_elsewhere() {
        let view = view();
        let page = html(&view, &["item:lifeorb"], Options::default());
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
        assert!(!page.contains("src="));
        assert!(!page.contains("<link"));
        assert!(!STYLE.contains("http") && !SCRIPT.contains("http"));
        // The only link elsewhere is to the repo. A log line can hold an address, but not
        // this, since its quotes are escaped.
        assert_eq!(page.matches("href=\"http").count(), 1);
        assert!(page.contains(&format!("<a href=\"{REPO}\">GitHub</a>")));
        assert!(page.contains("<a href=\"coverage.html#item:lifeorb\">item:lifeorb</a>"));
        // `example` is at the top, beside the index.
        assert!(page.contains("<a href=\"index.html\">All views</a>"));
    }
}
