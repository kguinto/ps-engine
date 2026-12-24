//! One step as a table: Showdown on one side, with what led to each line of its log, and the
//! engine's log on the other. `view/html.rs` puts the steps in a battle's page.
//!
//! The engine's side is the same as Showdown's for a step it played the same, and empty for one
//! it didn't try. For the step where it first differed, or stopped partway through,
//! `view/log_diff.rs` lines the two up, and lines far from any difference can be folded.
//!
//! What led to a line comes just above it: Showdown's trace on its side, then the engine's on
//! the other. The engine's is placed by its own log, so it stays with its own lines where the
//! two logs differ. In a step the engine stopped partway through, what it did after its last
//! line comes right after that line, where it stopped.

use std::fmt::Write;

use super::log_diff::{Pair, pair_up, split_difference};
use super::row_html::row_html;
use super::{EngineStep, Row, StepView, engine_event_filter, engine_event_kind};
use crate::engine_events::{ChangeLevel, EngineEvent};
use crate::frame::escape;
use crate::trace::CalculationStep;
use crate::verdict::Verdict;
use crate::wording::{engine_event, step_in_words};

/// What a line's row is called, to link to.
pub(super) fn line_id(step: usize, line: usize) -> String {
    format!("s{step}-l{line}")
}

/// Writes a step. `verdict` is the view's, and `differs` is the step and line where the engine
/// first differed.
pub(super) fn step_html(
    out: &mut String,
    index: usize,
    step: &StepView,
    verdict: &Verdict,
    differs: Option<(usize, usize)>,
) {
    let choices = step.heading(" · ");
    let class = match step.engine {
        EngineStep::Stopped { .. } => "differs",
        EngineStep::Played | EngineStep::NotReached => "mute",
    };
    let _ = write!(
        out,
        "<section id=\"step-{index}\"><h3>Step {index} <span class=\"mono mute\">{}</span></h3>\
         <div class=\"scroll\"><table class=\"rows\"><colgroup><col class=\"n\"><col><col class=\"n\"><col></colgroup>\
         <tr class=\"head\"><th></th><th>Showdown</th><th></th><th>Engine: <span class=\"{class}\">{}</span></th></tr>",
        escape(&choices),
        escape(&step.engine.describe(verdict))
    );
    let sides = Sides::new(step);
    let mut pairs = sides.pairs.iter().enumerate().peekable();
    let mut engine = step
        .engine_trace
        .iter()
        .filter(|event| event.is_shown(ChangeLevel::Player))
        .peekable();
    // Showdown's rows that led to its next line, waiting for it.
    let mut waiting: Vec<&Row> = Vec::new();
    let differences = step.damage_differences();
    let mut damage = 0;
    let mut lead_up = |out: &mut String, pair: Option<&Pair>, waiting: &mut Vec<&Row>| {
        if pair.is_none_or(|pair| pair.showdown.is_some()) {
            for row in waiting.drain(..) {
                showdown_row(out, row);
            }
        }
        let engine_line = pair.map_or(usize::MAX, |pair| pair.engine.unwrap_or(0));
        if pair.is_none_or(|pair| pair.engine.is_some()) {
            while let Some(event) = engine.next_if(|event| event.at() <= engine_line) {
                let mut differs = None;
                if matches!(event, EngineEvent::Damage { .. }) {
                    differs = differences.get(damage).copied().flatten();
                    damage += 1;
                }
                engine_row(out, event, differs);
            }
        }
    };
    // Where the engine stopped, in a step it stopped partway through: what it did after
    // its last line goes right after that line.
    let stopped_after = match (&step.engine, &sides.engine) {
        (EngineStep::Stopped { partway: true, .. }, Some(engine)) => match engine.len() {
            0 => {
                lead_up(out, None, &mut Vec::new());
                None
            }
            len => sides
                .pairs
                .iter()
                .position(|pair| pair.engine == Some(len - 1)),
        },
        _ => None,
    };
    for row in &step.rows {
        match row {
            Row::Line { number, .. } => {
                // Lines only the engine has come before the one that follows them.
                for (at, pair) in pairs.by_ref() {
                    lead_up(out, Some(pair), &mut waiting);
                    sides.row(out, index, at, differs);
                    if stopped_after == Some(at) {
                        lead_up(out, None, &mut Vec::new());
                    }
                    if pair.showdown == Some(number - 1) {
                        break;
                    }
                }
            }
            Row::Requests { .. } => {
                // Lines only the engine has, at the end of the log.
                for (at, pair) in pairs.by_ref() {
                    lead_up(out, Some(pair), &mut waiting);
                    sides.row(out, index, at, differs);
                    if stopped_after == Some(at) {
                        lead_up(out, None, &mut Vec::new());
                    }
                }
                lead_up(out, None, &mut waiting);
                showdown_row(out, row);
            }
            Row::State { .. } => showdown_row(out, row),
            _ => waiting.push(row),
        }
    }
    if step.quiet > 0 {
        let _ = write!(
            out,
            "<tr class=\"quiet\"><td></td><td>and {} effects that changed nothing</td><td></td><td></td></tr>",
            step.quiet
        );
    }
    out.push_str("</table></div></section>");
}

/// A row of Showdown's that isn't a line of its log.
fn showdown_row(out: &mut String, row: &Row) {
    let (kind, _, cell) = row_html(row);
    let _ = write!(
        out,
        "<tr class=\"kind-{kind}\"><td class=\"n\"></td><td>{cell}</td><td class=\"n\"></td><td></td></tr>"
    );
}

/// An event of the engine's trace, on its side.
/// A damage calculation has its steps folded, and says which first differs from
/// Showdown's, if one does.
fn engine_row(out: &mut String, event: &EngineEvent, differs: Option<(usize, &CalculationStep)>) {
    let cell = match event {
        EngineEvent::Damage { trace, .. } => {
            let (_, _, mut cell) = row_html(&Row::Damage {
                trace: trace.clone(),
            });
            if let Some((place, showdown)) = differs {
                let _ = write!(
                    cell,
                    "<div class=\"differs\">first differs from Showdown at <b>{}</b>: engine {}, Showdown {}</div>",
                    escape(&trace.steps[place].name),
                    escape(&step_in_words(&trace.steps[place])),
                    escape(&step_in_words(showdown))
                );
            }
            cell
        }
        _ => escape(&engine_event(event)),
    };
    // An order or a tie also hides with Showdown's rows of its kind.
    let also = engine_event_filter(event)
        .map(|kind| format!(" kind-{kind}"))
        .unwrap_or_default();
    let _ = write!(
        out,
        "<tr class=\"kind-engine{also}\"><td class=\"n\"></td><td></td><td class=\"n\"></td><td>\
         <span class=\"tag engine\">{}</span>{cell}</td></tr>",
        engine_event_kind(event),
    );
}

/// How many lines to keep around a difference when the ones that are the same are folded.
const CONTEXT: usize = 3;

/// Both logs of one step, lined up.
struct Sides<'a> {
    showdown: Vec<&'a str>,
    /// `None` if the engine didn't finish the step.
    engine: Option<Vec<&'a str>>,
    pairs: Vec<Pair>,
    /// Whether each pair is far from any difference, in a step that has one.
    far: Vec<bool>,
}

impl<'a> Sides<'a> {
    fn new(step: &'a StepView) -> Self {
        let showdown: Vec<_> = step
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Line { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let engine: Option<Vec<_>> = match &step.engine {
            EngineStep::Played => Some(showdown.clone()),
            EngineStep::Stopped { log, .. } => log
                .as_ref()
                .map(|log| log.iter().map(String::as_str).collect()),
            EngineStep::NotReached => None,
        };
        let pairs = match &engine {
            Some(engine) => pair_up(&showdown, engine),
            None => (0..showdown.len())
                .map(|at| Pair {
                    showdown: Some(at),
                    engine: None,
                })
                .collect(),
        };
        let mut sides = Self {
            showdown,
            engine,
            pairs,
            far: Vec::new(),
        };
        let changed: Vec<_> = (0..sides.pairs.len())
            .filter(|at| sides.changed(*at))
            .collect();
        sides.far = (0..sides.pairs.len())
            .map(|at| {
                // The nearest change on either side.
                let next = changed.partition_point(|change| *change < at);
                let near =
                    |change: Option<&usize>| change.is_some_and(|c| c.abs_diff(at) <= CONTEXT);
                !changed.is_empty()
                    && !near(changed.get(next))
                    && !near(next.checked_sub(1).and_then(|before| changed.get(before)))
            })
            .collect();
        sides
    }

    fn texts(&self, at: usize) -> (Option<&'a str>, Option<&'a str>) {
        let pair = self.pairs[at];
        let engine = self.engine.as_ref();
        (
            pair.showdown.map(|line| self.showdown[line]),
            pair.engine
                .and_then(|line| engine.map(|engine| engine[line])),
        )
    }

    fn changed(&self, at: usize) -> bool {
        let (showdown, engine) = self.texts(at);
        self.engine.is_some() && showdown != engine
    }

    /// Writes a line of both logs. The first of several to be folded has a button before it.
    fn row(&self, out: &mut String, step: usize, at: usize, differs: Option<(usize, usize)>) {
        if self.far[at] && (at == 0 || !self.far[at - 1]) {
            let count = self.far[at..].iter().take_while(|far| **far).count();
            let _ = write!(
                out,
                "<tr class=\"fold\"><td colspan=\"4\"><button type=\"button\">{count} lines the \
                 same</button></td></tr>"
            );
        }
        let Pair { showdown, engine } = self.pairs[at];
        let changed = self.changed(at);
        let (left, right) = self.texts(at);
        let mut class = "kind-line".to_owned();
        if self.far[at] {
            class += " far";
        }
        // An address counts Showdown's lines, so a line only the engine has gets none. If one is
        // the first difference, the link to it goes to its step.
        let mut id = String::new();
        if let Some(line) = showdown {
            id = format!(" id=\"{}\"", line_id(step, line + 1));
            if differs == Some((step, line + 1)) {
                class += " first";
            }
        }
        let number =
            |line: Option<usize>| line.map_or_else(String::new, |line| (line + 1).to_string());
        let cell = |text: Option<&str>, other: Option<&str>, side: &str| match text {
            None if changed => "<td class=\"gap\"></td>".to_owned(),
            None => "<td></td>".to_owned(),
            Some(text) if !changed => format!("<td class=\"line\">{}</td>", escape(text)),
            // All of it differs, so there's no part to point out.
            Some(text) if other.is_none() => {
                format!("<td class=\"line {side}\">{}</td>", escape(text))
            }
            Some(text) => {
                let [start, middle, end] = split_difference(text, other.unwrap_or_default());
                format!(
                    "<td class=\"line {side}\">{}<mark>{}</mark>{}</td>",
                    escape(start),
                    escape(middle),
                    escape(end)
                )
            }
        };
        let _ = write!(
            out,
            "<tr class=\"{class}\"{id}><td class=\"n\">{}</td>{}<td class=\"n\">{}</td>{}</tr>",
            number(showdown),
            cell(left, right, "was"),
            number(engine),
            cell(right, left, "now")
        );
    }
}
