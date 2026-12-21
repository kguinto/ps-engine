//! One row of a step as HTML: a line of the log, or something that led to one, such as a roll,
//! an effect or a damage calculation. `view/html.rs` puts them in a battle's page.

use super::{Row, draws, effect_did, holder, modifier, roll_value};
use crate::frame::escape;
use crate::trace::{DamageStep, DamageTrace};

/// A row's kind, for hiding it, its line number, if it's a line of the log, and its
/// cell.
pub(super) fn row_html(row: &Row) -> (&'static str, String, String) {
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
