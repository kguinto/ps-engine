//! The engine's trace of a step, in the parity viewer's terms, to set beside Showdown's
//! (`trace.rs`).
//!
//! The engine gives back a trace with every step: which effects' handlers ran, what
//! changed, each roll, each order it put actions or handlers in and each tie it met, each
//! placed by how many entries of its log came before it. A step that stops with an error
//! gives back the trace as far as it got, which is read the same way.
//! This names effects as coverage does (`ability:intimidate`), Pokémon by where they
//! were (`p1a`), and places each event by the lines of the engine's log in Showdown's
//! form, where a split entry is three lines, so that it lines up with the engine's log
//! in a view. It's only shown, never compared with Showdown: the two record different
//! things at different places.

use ps_engine::{
    Change, ConditionChange, DamageCalculation, Effect, Holder, LogEntry, RollId, RollRecord,
    RollValue, TraceEvent, Visibility,
};
use serde::{Deserialize, Serialize};

use crate::showdown::log::stat_name;
use crate::trace::{CalculationStep, DamageTrace, EffectTrace};

/// Something the engine did during a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EngineEvent {
    /// An effect's handler ran.
    Handler {
        /// Where in the engine's log: how many of its lines came before it.
        at: usize,
        /// Such as `ability:intimidate`: the names coverage uses.
        effect: String,
        /// Where its holder is, such as `p1a`; `p1` for a side; `None` for the field.
        holder: Option<String>,
        /// Showdown's name for the handler, such as `onStart`.
        handler: String,
        /// The moment it ran at, as roll names write it, such as `after-p1a`. Empty in a
        /// view made before handlers had one.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        moment: String,
    },
    /// Actions or handlers put in order.
    Order {
        /// Where in the engine's log.
        at: usize,
        /// The name of the roll that settles a tie in it.
        name: RollId,
        /// What was put in order, first to last.
        entries: Vec<OrderEntry>,
    },
    /// A tie the engine met.
    Tie {
        /// Where in the engine's log.
        at: usize,
        /// The roll's name, or the name it would have had.
        name: RollId,
        /// Each group of tied positions.
        tied: Vec<Vec<String>>,
        /// Whether the engine rolled for it, rather than leaving it since the order
        /// couldn't change anything.
        rolled: bool,
    },
    /// Something changed.
    Change {
        /// Where in the engine's log.
        at: usize,
        /// What, in a few words, such as `p2a atk 0 → -1`.
        text: String,
    },
    /// A damage calculation, step by step, in the same terms as Showdown's.
    Damage {
        /// Where in the engine's log: after the calculation ended.
        at: usize,
        /// The calculation.
        trace: DamageTrace,
    },
    /// A roll.
    Roll {
        /// Where in the engine's log.
        at: usize,
        /// Its name.
        id: RollId,
        /// Its result.
        value: RollValue,
        /// Where the result came from.
        from: RollFrom,
        /// The numbers drawn for it, if it was drawn.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        numbers: Vec<u32>,
    },
}

/// One thing in an order, with what put it there. A part the sort doesn't use is left
/// out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderEntry {
    /// Where it is, such as `p1a`.
    pub who: String,
    /// The move, as Showdown's order shows it, such as `nastyplot`, or the effect, as
    /// coverage names it, such as `ability:speedboost`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// Its priority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<i8>,
    /// The fraction added to its priority, in tenths.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraction: Option<i8>,
    /// The Speed it went by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<i32>,
    /// Its sub-order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_order: Option<u8>,
}

/// Where a roll's result came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollFrom {
    /// Numbers from the recording.
    Drawn,
    /// Given by name.
    Chosen,
    /// The likeliest result.
    Likeliest,
}

impl EngineEvent {
    /// Where in the engine's log it happened.
    #[must_use]
    pub const fn at(&self) -> usize {
        match self {
            Self::Handler { at, .. }
            | Self::Change { at, .. }
            | Self::Damage { at, .. }
            | Self::Roll { at, .. }
            | Self::Order { at, .. }
            | Self::Tie { at, .. } => *at,
        }
    }
}

/// A step's trace in the viewer's terms, from what the step gave back: its log, rolls
/// and trace, whether it finished ([`StepOutput`](ps_engine::StepOutput)) or stopped
/// partway ([`StoppedStep`](ps_engine::StoppedStep)).
#[must_use]
pub fn events(log: &[LogEntry], rolls: &[RollRecord], trace: &[TraceEvent]) -> Vec<EngineEvent> {
    let lines = lines_before(log);
    trace
        .iter()
        .filter_map(|event| event_of(event, &lines, rolls))
        .collect()
}

/// How many lines in Showdown's form come before each entry of the log, and after it.
fn lines_before(log: &[LogEntry]) -> Vec<usize> {
    let mut lines = vec![0];
    for entry in log {
        let size = match entry {
            LogEntry::Line(_) => 1,
            LogEntry::Split { .. } => 3,
        };
        lines.push(lines.last().copied().unwrap_or_default() + size);
    }
    lines
}

fn event_of(event: &TraceEvent, lines: &[usize], rolls: &[RollRecord]) -> Option<EngineEvent> {
    // The engine places every event within its log, and every roll it points to is in the
    // step's rolls, so anything else is a bug in it to show, not to hide.
    let place = |at: &usize| {
        *lines
            .get(*at)
            .expect("the engine places an event within its log")
    };
    Some(match event {
        TraceEvent::Handler {
            at,
            effect,
            holder,
            handler,
            moment,
        } => EngineEvent::Handler {
            at: place(at),
            effect: effect_name(*effect),
            holder: holder_name(holder),
            handler: handler.showdown_name().to_owned(),
            moment: moment.to_string(),
        },
        TraceEvent::Order { at, name, entries } => EngineEvent::Order {
            at: place(at),
            name: *name,
            entries: entries.iter().map(order_entry).collect(),
        },
        TraceEvent::Tie {
            at,
            name,
            tied,
            rolled,
        } => EngineEvent::Tie {
            at: place(at),
            name: *name,
            tied: tied
                .iter()
                .map(|group| group.iter().map(ToString::to_string).collect())
                .collect(),
            rolled: *rolled,
        },
        // Showdown's private notes, which nobody sees, are left out until the view can be
        // asked for them (#287).
        TraceEvent::Change { change, .. } if change.visibility() == Visibility::Internal => {
            return None;
        }
        TraceEvent::Change { at, change } => EngineEvent::Change {
            at: place(at),
            text: change_text(change),
        },
        TraceEvent::Damage { at, calculation } => EngineEvent::Damage {
            at: place(at),
            trace: damage_trace(calculation),
        },
        TraceEvent::Roll { at, roll, drawn } => {
            let record = rolls
                .get(*roll)
                .expect("the engine points to a roll it made");
            let from = if record.chosen {
                RollFrom::Chosen
            } else if *drawn {
                RollFrom::Drawn
            } else {
                RollFrom::Likeliest
            };
            EngineEvent::Roll {
                at: place(at),
                id: record.id,
                value: record.value.clone(),
                from,
                numbers: if from == RollFrom::Drawn {
                    record.numbers.clone()
                } else {
                    Vec::new()
                },
            }
        }
        // A kind of event this doesn't know yet, from a newer engine, is left out rather
        // than stopping the view.
        _ => return None,
    })
}

fn order_entry(entry: &ps_engine::OrderEntry) -> OrderEntry {
    OrderEntry {
        who: entry.position.to_string(),
        what: entry.what.map(|what| match what {
            Effect::Move(id) => id.to_string(),
            other => effect_name(other),
        }),
        priority: entry.priority,
        fraction: entry.fraction,
        speed: entry.speed,
        sub_order: entry.sub_order,
    }
}

/// A damage calculation in the terms of Showdown's trace. An effect on a step is the
/// user's if it's an ability, and otherwise the field's or the move's.
fn damage_trace(calculation: &DamageCalculation) -> DamageTrace {
    let user = holder_name(&Holder::Pokemon(calculation.user)).unwrap_or_default();
    let steps: Vec<CalculationStep> = calculation
        .steps
        .iter()
        .map(|step| CalculationStep {
            name: step.name.to_owned(),
            from: step.from.map(Into::into),
            to: step.to.into(),
            modifier: step.modifier,
            stage: step.stage.map(i32::from),
            effects: step
                .effects
                .iter()
                .map(|effect| EffectTrace {
                    effect: effect_name(*effect),
                    holder: matches!(effect, Effect::Ability(_)).then(|| user.clone()),
                    event: String::new(),
                    modifier: None,
                    returned: None,
                    wrote: false,
                    drew: false,
                })
                .collect(),
        })
        .collect();
    let adds_up = adds_up(&calculation.steps, calculation.damage);
    DamageTrace {
        user,
        move_id: calculation.id.to_string(),
        target: holder_name(&Holder::Pokemon(calculation.target)).unwrap_or_default(),
        result: calculation.damage.into(),
        crit: calculation.crit,
        steps,
        adds_up,
    }
}

/// Whether each step of the damage itself, from the base damage, starts where the one
/// before ended, and the last ends at the damage, as the harness checks Showdown's.
fn adds_up(steps: &[ps_engine::CalculationStep], damage: u32) -> bool {
    let Some(start) = steps.iter().position(|step| step.name == "base-damage") else {
        return steps.is_empty();
    };
    let chain = &steps[start..];
    chain
        .windows(2)
        .all(|pair| pair[1].from == Some(pair[0].to))
        && chain.last().is_some_and(|last| last.to == damage)
}

/// An effect as coverage names it: `ability:intimidate`.
fn effect_name(effect: Effect) -> String {
    let kind = match effect {
        Effect::Move(_) => "move",
        Effect::Ability(_) => "ability",
        Effect::Item(_) => "item",
        Effect::Condition(_) => "condition",
    };
    format!("{kind}:{}", effect.name())
}

/// Where a holder is: `p1a`, or `p1` for a side or a Pokémon off the field.
fn holder_name(holder: &Holder) -> Option<String> {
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

fn change_text(change: &Change) -> String {
    let who = |pokemon: &ps_engine::PokemonRef| {
        holder_name(&Holder::Pokemon(*pokemon)).unwrap_or_default()
    };
    match change {
        Change::Boost {
            pokemon,
            stat,
            from,
            to,
        } => format!("{} {} {from} → {to}", who(pokemon), stat_name(*stat)),
        Change::Hp { pokemon, from, to } => format!("{} HP {from} → {to}", who(pokemon)),
        Change::Pp {
            pokemon,
            id,
            from,
            to,
        } => format!("{} {id} PP {from} → {to}", who(pokemon)),
        Change::Ability { pokemon, from, to } => {
            format!("{} ability {from} → {to}", who(pokemon))
        }
        Change::ItemUsedUp { pokemon, item } => format!("{} used up {item}", who(pokemon)),
        Change::ItemGiven { from, to, item } => {
            format!("{} gave {item} to {}", who(from), who(to))
        }
        Change::Status {
            pokemon, status, ..
        } => format!("{} status {status:?}", who(pokemon)),
        Change::StatusCured { pokemon, status } => {
            format!("{} status {status:?} cured", who(pokemon))
        }
        Change::Fainted { pokemon } => format!("{} fainted", who(pokemon)),
        Change::Dragged { out, came_in } => {
            format!("{} dragged out for {}", who(out), who(came_in))
        }
        Change::Condition {
            on,
            effect,
            what,
            left,
            ..
        } => {
            let on = holder_name(on).unwrap_or_else(|| "field".to_owned());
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
            format!("{} on {on}: {passed}{left}", effect.name())
        }
        Change::MarkedFainted { pokemon, marked } => {
            let what = if *marked {
                "marked"
            } else {
                "no longer marked"
            };
            format!("{} {what} fainted", who(pokemon))
        }
        Change::Switched { out, came_in } => {
            format!("{} switched out for {}", who(out), who(came_in))
        }
        Change::LeftField { pokemon } => format!("{} left the field", who(pokemon)),
        Change::Lineup { side, lineup } => {
            let places: Vec<String> = lineup.iter().map(ToString::to_string).collect();
            format!("{side} lineup {}", places.join(" "))
        }
        Change::Forme {
            pokemon, species, ..
        } => format!("{} forme → {species}", who(pokemon)),
        Change::CanMega { pokemon, to } => match to {
            Some(forme) => format!("{} can Mega Evolve into {forme}", who(pokemon)),
            None => format!("{} can't Mega Evolve", who(pokemon)),
        },
        Change::ItemLost { pokemon, item } => format!("{} lost {item}", who(pokemon)),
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
            format!("{} {id} {what}", who(pokemon))
        }
        Change::Trapped { pokemon, from, to } => {
            format!("{} trapped {from:?} → {to:?}", who(pokemon))
        }
        Change::Unseen { pokemon, to, .. } => format!("{} unseen {to:?}", who(pokemon)),
        Change::Revealed { side, revealed } => format!("{side} revealed {revealed:?}"),
        _ => "a change the viewer doesn't know yet".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_entry_is_three_lines() {
        use ps_engine::{Line, LineKind, SideId};
        let line = || Line {
            kind: LineKind::Upkeep,
            args: Vec::new(),
        };
        let log = [
            LogEntry::Line(line()),
            LogEntry::Split {
                side: SideId::P1,
                secret: line(),
                public: Some(line()),
            },
            LogEntry::Line(line()),
        ];
        assert_eq!(lines_before(&log), [0, 1, 4, 5]);
    }
}
