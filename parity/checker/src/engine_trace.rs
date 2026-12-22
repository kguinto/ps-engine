//! The engine's trace of a step, in the parity viewer's terms, to set beside Showdown's
//! (`trace.rs`).
//!
//! The engine gives back a trace with every step: which effects' handlers ran, what
//! changed and each roll, each placed by how many entries of its log came before it.
//! This names effects as coverage does (`ability:intimidate`), Pokémon by where they
//! were (`p1a`), and places each event by the lines of the engine's log in Showdown's
//! form, where a split entry is three lines, so that it lines up with the engine's log
//! in a view. It's only shown, never compared with Showdown: the two record different
//! things at different places.

use ps_engine::{
    Change, Effect, Holder, LogEntry, Remaining, RollId, RollRecord, RollValue, StepOutput,
    TraceEvent,
};
use serde::{Deserialize, Serialize};

use crate::showdown::log::stat_name;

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
    },
    /// Something changed.
    Change {
        /// Where in the engine's log.
        at: usize,
        /// What, in a few words, such as `p2a atk 0 → -1`.
        text: String,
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
            Self::Handler { at, .. } | Self::Change { at, .. } | Self::Roll { at, .. } => *at,
        }
    }
}

/// A step's trace in the viewer's terms.
#[must_use]
pub fn events(output: &StepOutput) -> Vec<EngineEvent> {
    let lines = lines_before(&output.log);
    output
        .trace
        .iter()
        .filter_map(|event| event_of(event, &lines, &output.rolls))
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
    let place = |at: &usize| lines.get(*at).copied().unwrap_or_default();
    Some(match event {
        TraceEvent::Handler {
            at,
            effect,
            holder,
            handler,
        } => EngineEvent::Handler {
            at: place(at),
            effect: effect_name(*effect),
            holder: holder_name(holder),
            handler: handler.showdown_name().to_owned(),
        },
        TraceEvent::Change { at, change } => EngineEvent::Change {
            at: place(at),
            text: change_text(change),
        },
        TraceEvent::Roll { at, roll, drawn } => {
            let record = rolls.get(*roll)?;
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
        // An event this doesn't know yet is left out, rather than stopping the view.
        _ => return None,
    })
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
        Holder::Field => None,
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
        Change::ItemUsedUp { pokemon, item } => format!("{} used up {item}", who(pokemon)),
        Change::Condition { on, name, left } => {
            let on = holder_name(on).unwrap_or_else(|| "field".to_owned());
            let left = match left {
                Remaining::Turns(1) => "1 turn left".to_owned(),
                Remaining::Turns(turns) => format!("{turns} turns left"),
                Remaining::UntilEnded => "until it's ended".to_owned(),
                Remaining::Ended => "ended".to_owned(),
            };
            format!("{name} on {on}: {left}")
        }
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
