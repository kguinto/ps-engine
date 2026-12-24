//! The words and lines the parity viewer writes: one place for how a number, a change, an
//! effect or an event of either trace is put into text.
//!
//! The terminal view (`view/text.rs`) and the pages (`view/*_html.rs`) are built from the
//! same views, so they share this: the helpers that say a modifier, a roll's value or a
//! calculation's step, how an event of the engine's trace reads in a few words
//! ([`engine_event`], which the pages show), and the terminal's line format.
//!
//! **The line format.** Every line from the engine's trace is `[kind|field|field…]`.
//! Showdown's protocol lines stay as they are, always starting with `|`. A line from
//! Showdown's trace (the harness's recording) is `[showdown kind|…]`. Only a change
//! carries a level, which is who Showdown lets see it: `[change:log|p2a|HP 235 → 183]`,
//! `[change:player|p1a|rockslide PP 10 → 9]`, `[change:internal|p1a|last move none →
//! rockslide]`. The Pokémon (or `p1` for a side, or `field`) is a field of its own, so
//! `grep '|p2a|'` finds what happened to it. A calculation's steps are indented beneath
//! its line. [`engine_line`] writes the engine's, and [`showdown_line`] Showdown's.
//!
//! [`change_words`] names every [`Change`] with no catch-all, so a new variant doesn't
//! build until it's worded here.

use std::fmt::Write;

use ps_engine::{Change, ConditionChange, Effect, Holder, Pick, PokemonRef, RollValue};

use crate::engine_events::{EngineEvent, OrderEntry, RollFrom};
use crate::showdown::log::stat_name;
use crate::trace::{
    AccuracyTrace, CalculationStep, DamageTrace, EffectTrace, SpeedTrace, StackFrame,
};

/// A modifier in 4096ths, as a fraction: `5324/4096`, or `1.5` where that's exact.
#[must_use]
pub fn modifier(in4096: u32) -> String {
    match in4096 {
        m if m % 4096 == 0 => (m / 4096).to_string(),
        2048 => "0.5".to_owned(),
        3072 => "0.75".to_owned(),
        6144 => "1.5".to_owned(),
        m => format!("{m}/4096"),
    }
}

/// A roll's value in a few words, such as `p2b, p1a` for an order.
#[must_use]
pub fn roll_value(value: &RollValue) -> String {
    match value {
        RollValue::Order(order) => order
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        RollValue::Pick(Pick::Position(position)) => position.to_string(),
        RollValue::Pick(Pick::Nothing) => "nothing".to_owned(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Showdown's draws for ties and targets, in a few words.
#[must_use]
pub fn draws(ties: usize, targets: usize) -> String {
    let count = |n: usize, what: &str| match n {
        0 => None,
        1 => Some(format!("1 number for {what}")),
        n => Some(format!("{n} numbers for {what}")),
    };
    [count(ties, "ties"), count(targets, "targets")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// What an effect did, in a few words.
#[must_use]
pub fn effect_did(effect: &EffectTrace) -> String {
    let mut did = Vec::new();
    if let Some(m) = effect.modifier {
        did.push(format!("modifier now ×{}", modifier(m)));
    }
    if let Some(returned) = &effect.returned {
        did.push(format!("returned {returned}"));
    }
    if effect.wrote {
        did.push("wrote to the log".to_owned());
    }
    if effect.drew {
        did.push("drew a number".to_owned());
    }
    did.join(", ")
}

/// An effect on a step of a calculation, for showing: what it is, whose, and what it
/// did, if that's known.
#[must_use]
pub fn step_effect(effect: &EffectTrace) -> String {
    let did = effect_did(effect);
    if did.is_empty() {
        format!("{} ({})", effect.effect, holder(effect))
    } else {
        format!("{} ({}): {did}", effect.effect, holder(effect))
    }
}

/// Who has an effect, for showing: `p1a`, `p1`, or `field`.
#[must_use]
pub fn holder(effect: &EffectTrace) -> &str {
    effect.holder.as_deref().unwrap_or("field")
}

/// A frame of Showdown's stack trace, as V8 writes one, without the column.
#[must_use]
pub fn stack_frame(frame: &StackFrame) -> String {
    format!("at {} ({}:{})", frame.call, frame.file, frame.line)
}

/// Who a damage calculation is between: `p1a rockslide → p2a`.
#[must_use]
pub fn damage_head(trace: &DamageTrace) -> String {
    format!("{} {} → {}", trace.user, trace.move_id, trace.target)
}

/// What a damage calculation came to: `52, a critical hit`.
#[must_use]
pub fn damage_outcome(trace: &DamageTrace) -> String {
    let mut text = trace.result.to_string();
    if trace.crit {
        text.push_str(", a critical hit");
    }
    text + adds_up(trace.adds_up)
}

/// A damage calculation in one line.
#[must_use]
pub fn damage_summary(trace: &DamageTrace) -> String {
    format!("{}: {}", damage_head(trace), damage_outcome(trace))
}

/// What a speed came to, and whether its steps add up.
#[must_use]
pub fn speed_outcome(trace: &SpeedTrace) -> String {
    format!("{}{}", trace.result, adds_up(trace.adds_up))
}

/// How a speed was worked out, in one line.
#[must_use]
pub fn speed_summary(trace: &SpeedTrace) -> String {
    format!("{}: {}", trace.who, speed_outcome(trace))
}

/// Who an accuracy is between: `p1a rockslide → p2a`.
#[must_use]
pub fn accuracy_head(trace: &AccuracyTrace) -> String {
    format!("{} {} → {}", trace.user, trace.move_id, trace.target)
}

/// What an accuracy came to: `90%`, or `can't miss`.
#[must_use]
pub fn accuracy_outcome(trace: &AccuracyTrace) -> String {
    let result = if trace.result == true {
        "can't miss".to_owned()
    } else {
        format!("{}%", trace.result)
    };
    format!("{result}{}", adds_up(trace.adds_up))
}

/// How an accuracy was worked out, in one line.
#[must_use]
pub fn accuracy_summary(trace: &AccuracyTrace) -> String {
    format!("{}: {}", accuracy_head(trace), accuracy_outcome(trace))
}

fn adds_up(adds_up: bool) -> &'static str {
    if adds_up {
        ""
    } else {
        " (its steps don't add up)"
    }
}

/// One step of a calculation in one line.
#[must_use]
pub fn calculation_step(step: &CalculationStep) -> String {
    let mut text = format!("{:<14}", step.name);
    if let Some(from) = &step.from {
        let _ = write!(text, "{from} → ");
    }
    let _ = write!(text, "{}", step.to);
    if let Some(m) = step.modifier {
        let _ = write!(text, "  ×{}", modifier(m));
    }
    if let Some(stage) = step.stage {
        let _ = write!(text, "  stage {stage:+}");
    }
    for effect in &step.effects {
        let _ = write!(text, "  [{}]", step_effect(effect));
    }
    text
}

/// One event of the engine's trace in a few words.
#[must_use]
pub fn engine_event(event: &EngineEvent) -> String {
    match event {
        EngineEvent::Handler {
            effect,
            holder,
            handler,
            moment,
            ..
        } => {
            let mut text = format!(
                "{effect} ({}) {handler}",
                holder.as_deref().unwrap_or("field")
            );
            if !moment.is_empty() {
                let _ = write!(text, " at {moment}");
            }
            text
        }
        EngineEvent::Order { name, entries, .. } => {
            let entries: Vec<_> = entries.iter().map(order_entry).collect();
            format!("{name}: {}", entries.join(" → "))
        }
        EngineEvent::Tie {
            name, tied, rolled, ..
        } => {
            let groups: Vec<_> = tied.iter().map(|group| group.join(", ")).collect();
            let rolled = if *rolled {
                ""
            } else {
                " (not rolled: the order couldn't change anything)"
            };
            format!("{name}: {}{rolled}", groups.join("; "))
        }
        EngineEvent::Change { who, text, .. } => format!("{who} {text}"),
        EngineEvent::Damage { trace, .. } => damage_summary(trace),
        EngineEvent::Roll {
            id,
            value,
            from,
            numbers,
            ..
        } => {
            let from = match from {
                RollFrom::Drawn => {
                    let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
                    format!("drawn: {}", numbers.join(", "))
                }
                RollFrom::Chosen => "given by name".to_owned(),
                RollFrom::Likeliest => "the likeliest".to_owned(),
            };
            format!("{id} = {} ({from})", roll_value(value))
        }
    }
}

/// One thing in an order, as Showdown's order shows a move: `p2b nastyplot (priority 0,
/// speed 50)`, with a fraction of priority written into the priority, as Showdown adds
/// it, and a sub-order if there is one.
fn order_entry(entry: &OrderEntry) -> String {
    let mut text = entry.who.clone();
    if let Some(what) = &entry.what {
        let _ = write!(text, " {what}");
    }
    let mut parts = Vec::new();
    if let Some(priority) = entry.priority {
        parts.push(format!(
            "priority {}",
            tenths(i32::from(priority) * 10 + i32::from(entry.fraction.unwrap_or(0)))
        ));
    }
    if let Some(speed) = entry.speed {
        parts.push(format!("speed {speed}"));
    }
    if let Some(sub_order) = entry.sub_order {
        parts.push(format!("sub-order {sub_order}"));
    }
    if !parts.is_empty() {
        let _ = write!(text, " ({})", parts.join(", "));
    }
    text
}

/// A number of tenths as a decimal, as JavaScript writes it: `1`, `0.1`, `-0.1`.
pub(crate) fn tenths(tenths: i32) -> String {
    let sign = if tenths < 0 { "-" } else { "" };
    let (whole, tenth) = (tenths.abs() / 10, tenths.abs() % 10);
    if tenth == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{tenth}")
    }
}

/// A step of a calculation in a few words: `stab 51 → 76 ×1.5`.
#[must_use]
pub fn step_in_words(step: &CalculationStep) -> String {
    let mut text = step.name.clone();
    if let Some(from) = &step.from {
        let _ = write!(text, " {from} →");
    }
    let _ = write!(text, " {}", step.to);
    if let Some(m) = step.modifier {
        let _ = write!(text, " ×{}", modifier(m));
    }
    if let Some(stage) = step.stage {
        let _ = write!(text, " stage {stage:+}");
    }
    text
}

/// An effect as coverage names it: `ability:intimidate`.
#[must_use]
pub fn effect_name(effect: Effect) -> String {
    let kind = match effect {
        Effect::Move(_) => "move",
        Effect::Ability(_) => "ability",
        Effect::Item(_) => "item",
        Effect::Condition(_) => "condition",
    };
    format!("{kind}:{}", effect.name())
}

/// Where a holder is: `p1a`, or `p1` for a side or a Pokémon off the field.
#[must_use]
pub fn holder_name(holder: &Holder) -> Option<String> {
    match holder {
        Holder::Pokemon(pokemon) => Some(pokemon.position.map_or_else(
            || pokemon.looks_like.side.to_string(),
            |position| position.to_string(),
        )),
        Holder::Side(side) => Some(side.to_string()),
        Holder::Slot(position) => Some(position.to_string()),
        // The whole field has no place, nor does a kind of holder added later.
        _ => None,
    }
}

/// A change, as who it's about and what happened: `p2a`, `atk 0 → -1`. A change about a
/// side says `p1`, and one about no one in particular, `field`.
///
/// Every kind of change is named here, with no catch-all, so that a new one has to be
/// worded before the checker builds.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "one arm for each kind of change, with no catch-all"
)]
pub fn change_words(change: &Change) -> (String, String) {
    let who = |pokemon: &PokemonRef| holder_name(&Holder::Pokemon(*pokemon)).unwrap_or_default();
    let move_or_none =
        |id: Option<ps_engine::MoveId>| id.map_or("none".to_owned(), |id| id.to_string());
    match change {
        Change::Boost {
            pokemon,
            stat,
            from,
            to,
        } => (who(pokemon), format!("{} {from} → {to}", stat_name(*stat))),
        Change::Hp { pokemon, from, to } => (who(pokemon), format!("HP {from} → {to}")),
        Change::Pp {
            pokemon,
            id,
            from,
            to,
        } => (who(pokemon), format!("{id} PP {from} → {to}")),
        Change::Ability { pokemon, from, to } => (who(pokemon), format!("ability {from} → {to}")),
        Change::ItemUsedUp { pokemon, item } => (who(pokemon), format!("used up {item}")),
        Change::ItemGiven { from, to, item } => (who(from), format!("gave {item} to {}", who(to))),
        Change::Status {
            pokemon, status, ..
        } => (who(pokemon), format!("status {status:?}")),
        Change::StatusCured { pokemon, status } => {
            (who(pokemon), format!("status {status:?} cured"))
        }
        Change::Fainted { pokemon } => (who(pokemon), "fainted".to_owned()),
        Change::Dragged { out, came_in } => (who(out), format!("dragged out for {}", who(came_in))),
        Change::Condition {
            on,
            effect,
            what,
            left,
            ..
        } => {
            let left = match (what, left) {
                (ConditionChange::Ended, _) => "ended".to_owned(),
                (ConditionChange::Changed, _) => "changed".to_owned(),
                (_, Some(1)) => "1 turn left".to_owned(),
                (_, Some(turns)) => format!("{turns} turns left"),
                (_, None) => "until it's ended".to_owned(),
            };
            // Baton Pass's copy says so, as the one it came from ends without a change, and
            // a condition started again says its state changed.
            let passed = match what {
                ConditionChange::Copied => "passed on, ",
                ConditionChange::Restarted => "started again, ",
                _ => "",
            };
            (
                holder_name(on).unwrap_or_else(|| "field".to_owned()),
                format!("{}: {passed}{left}", effect.name()),
            )
        }
        Change::MarkedFainted { pokemon, marked } => {
            let what = if *marked {
                "marked fainted"
            } else {
                "no longer marked fainted"
            };
            (who(pokemon), what.to_owned())
        }
        Change::Switched { out, came_in } => {
            (who(out), format!("switched out for {}", who(came_in)))
        }
        Change::LeftField { pokemon } => (who(pokemon), "left the field".to_owned()),
        Change::Lineup { side, lineup } => {
            let places: Vec<String> = lineup.iter().map(ToString::to_string).collect();
            (side.to_string(), format!("lineup {}", places.join(" ")))
        }
        Change::Forme {
            pokemon, species, ..
        } => (who(pokemon), format!("forme → {species}")),
        Change::CanMega { pokemon, to } => (
            who(pokemon),
            match to {
                Some(forme) => format!("can Mega Evolve into {forme}"),
                None => "can't Mega Evolve".to_owned(),
            },
        ),
        Change::ItemLost { pokemon, item } => (who(pokemon), format!("lost {item}")),
        Change::Disabled {
            pokemon,
            id,
            disabled,
            hidden,
        } => {
            let what = match (disabled, hidden) {
                (false, _) => "not disabled",
                (true, false) => "disabled",
                (true, true) => "disabled out of sight",
            };
            (who(pokemon), format!("{id} {what}"))
        }
        Change::Trapped { pokemon, from, to } => {
            (who(pokemon), format!("trapped {from:?} → {to:?}"))
        }
        Change::Unseen { pokemon, to, .. } => (who(pokemon), format!("unseen {to:?}")),
        Change::Revealed { side, revealed } => (side.to_string(), format!("revealed {revealed:?}")),
        Change::AbilityState { pokemon, from, to } => {
            (who(pokemon), format!("ability state {from:?} → {to:?}"))
        }
        Change::StartOrder {
            pokemon,
            of,
            from,
            to,
        } => (
            who(pokemon),
            format!("{of:?} start order {from:?} → {to:?}"),
        ),
        Change::Numbered { order } => ("field".to_owned(), format!("handed out order {order:?}")),
        Change::RecordedSpeed { pokemon, from, to } => {
            (who(pokemon), format!("recorded Speed {from} → {to}"))
        }
        Change::LastMove { pokemon, from, to } => (
            who(pokemon),
            format!("last move {} → {}", move_or_none(*from), move_or_none(*to)),
        ),
        Change::MoveWorked {
            pokemon,
            this_turn,
            last_turn,
        } => (
            who(pokemon),
            format!("move worked: this turn {this_turn}, last turn {last_turn}"),
        ),
        Change::ActiveTurns { pokemon, from, to } => {
            (who(pokemon), format!("active turns {from} → {to}"))
        }
        Change::MoveUsed { pokemon, id, used } => (who(pokemon), format!("{id} used {used}")),
        Change::AttackedBy { pokemon, attackers } => {
            (who(pokemon), format!("attacked by {attackers:?}"))
        }
    }
}

/// A line of a trace, as `[kind|field|field…]`.
#[must_use]
pub fn line(kind: &str, fields: &[&str]) -> String {
    let mut text = format!("[{kind}");
    for field in fields {
        let _ = write!(text, "|{field}");
    }
    text.push(']');
    text
}

/// A line of Showdown's trace: `[showdown kind|…]`.
#[must_use]
pub fn showdown_line(kind: &str, fields: &[&str]) -> String {
    line(&format!("showdown {kind}"), fields)
}

/// An event of the engine's trace as a line, without a calculation's steps: `[roll|…]`,
/// `[handler|…]`, `[order|…]`, `[tie|…]`, `[damage|…]` or `[change:<level>|…]`.
#[must_use]
pub fn engine_line(event: &EngineEvent) -> String {
    match event {
        EngineEvent::Handler {
            effect,
            holder,
            handler,
            moment,
            ..
        } => {
            let holder = holder.as_deref().unwrap_or("field");
            let mut fields = vec![effect.as_str(), holder, handler.as_str()];
            if !moment.is_empty() {
                fields.push(moment);
            }
            line("handler", &fields)
        }
        EngineEvent::Order { name, entries, .. } => {
            let entries: Vec<_> = entries.iter().map(order_entry).collect();
            line("order", &[&name.to_string(), &entries.join(" → ")])
        }
        EngineEvent::Tie {
            name, tied, rolled, ..
        } => {
            let groups: Vec<_> = tied.iter().map(|group| group.join(", ")).collect();
            let name = name.to_string();
            let groups = groups.join("; ");
            if *rolled {
                line("tie", &[&name, &groups])
            } else {
                line("tie", &[&name, &groups, "not rolled"])
            }
        }
        EngineEvent::Change {
            level, who, text, ..
        } => line(&format!("change:{}", level.name()), &[who, text]),
        EngineEvent::Damage { trace, .. } => {
            line("damage", &[&damage_head(trace), &damage_outcome(trace)])
        }
        EngineEvent::Roll {
            id,
            value,
            from,
            numbers,
            ..
        } => {
            let from = match from {
                RollFrom::Drawn => {
                    let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
                    format!("drawn: {}", numbers.join(", "))
                }
                RollFrom::Chosen => "given by name".to_owned(),
                RollFrom::Likeliest => "the likeliest".to_owned(),
            };
            line(
                "roll",
                &[&id.to_string(), &format!("{} ({from})", roll_value(value))],
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_are_counted_in_words() {
        assert_eq!(draws(0, 2), "2 numbers for targets");
        assert_eq!(draws(1, 3), "1 number for ties, 3 numbers for targets");
    }

    #[test]
    fn modifiers_are_shown_as_fractions_of_4096() {
        assert_eq!(modifier(5324), "5324/4096");
        assert_eq!(modifier(6144), "1.5");
        assert_eq!(modifier(4096), "1");
    }

    #[test]
    fn a_line_has_its_kind_and_then_its_fields() {
        assert_eq!(line("roll", &["a", "b"]), "[roll|a|b]");
        assert_eq!(
            showdown_line("roll", &["3", "1 of 16 → 5"]),
            "[showdown roll|3|1 of 16 → 5]"
        );
    }
}
