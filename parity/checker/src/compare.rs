//! Finds the first thing that differs between a step on Showdown and the same step on
//! the engine.
//!
//! The parts are compared in order: the rolls, then ties, the log, the requests and
//! the state. The first part to go wrong usually says most about why. A difference
//! names the part and where in it, such as a line of the log or a path into the
//! state, and shows what came just before.

use std::fmt;

use serde_json::Value;

use crate::recording::{Requests, Roll, Snapshot, Step};

/// What the engine did in one step, in the form the recordings use.
#[derive(Clone, Debug)]
pub struct Played {
    /// The rolls it made from the list of numbers.
    pub rolls: Vec<Roll>,
    /// Ties it had to break that Showdown didn't have.
    ///
    /// Only this direction is checked. Showdown breaks ties where the order can't
    /// matter, and the engine doesn't roll for those, so a tie only in the recording
    /// is expected. A tie the engine does break is looked up by its name in the
    /// recording, and played in Showdown's order; if the name isn't there, it lands
    /// here.
    pub unexpected_ties: Vec<String>,
    /// The raw log.
    pub log: Vec<String>,
    /// What it asked each side next.
    pub requests: Requests,
    /// The state afterwards.
    pub state: Snapshot,
}

/// The first thing that differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// Which step, from 0. `None` for the setup.
    pub step: Option<usize>,
    /// What kind of thing.
    pub part: Part,
    /// Where in it, such as a line of the log or a path into the state.
    pub place: String,
    /// What Showdown has.
    pub showdown: String,
    /// What the engine has.
    pub engine: String,
    /// What came just before, the same on both sides.
    pub before: Vec<String>,
}

/// The parts of a step, in the order they're compared: the first to go wrong says the
/// most about why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The random numbers it used, and for what.
    Rolls,
    /// Speed ties.
    Ties,
    /// The log.
    Log,
    /// What the players were asked.
    Requests,
    /// The state.
    State,
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Rolls => "rolls",
            Self::Ties => "ties",
            Self::Log => "log",
            Self::Requests => "requests",
            Self::State => "state",
        })
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.step {
            Some(step) => writeln!(f, "step {step}, {} {}", self.part, self.place)?,
            None => writeln!(f, "setup, {} {}", self.part, self.place)?,
        }
        for line in &self.before {
            writeln!(f, "              {line}")?;
        }
        writeln!(f, "    showdown: {}", self.showdown)?;
        write!(f, "    engine:   {}", self.engine)
    }
}

/// How many lines to show before a difference.
const CONTEXT: usize = 4;
const NOTHING: &str = "(nothing)";

/// Compares one step. `index` is only used for describing a difference.
#[must_use]
pub fn step(index: usize, expected: &Step, played: &Played) -> Option<Difference> {
    let difference = |part, (place, showdown, engine, before)| Difference {
        step: Some(index),
        part,
        place,
        showdown,
        engine,
        before,
    };
    let log = || lists(&expected.log, &played.log, String::clone);
    let rolls = || {
        lists(&expected.rolls, &played.rolls, |Roll(possible, number)| {
            format!("1 of {possible}, from {number}")
        })
    };
    let ties = || {
        let tie = played.unexpected_ties.first()?;
        let place = tie.clone();
        Some((place, "no tie".to_owned(), "a tie".to_owned(), Vec::new()))
    };
    // A wrong log line is easier to understand than the wrong rolls behind it, so when
    // rolls differ, show how far the log agreed.
    if let Some(mut found) = rolls() {
        let same = expected.log.iter().zip(&played.log);
        let same = same.take_while(|(a, b)| a == b).count();
        found.3 = tail(&expected.log[..same]);
        return Some(difference(Part::Rolls, found));
    }
    ties()
        .map(|found| difference(Part::Ties, found))
        .or_else(|| log().map(|found| difference(Part::Log, found)))
        .or_else(|| {
            values(&expected.requests, &played.requests)
                .map(|found| difference(Part::Requests, found))
        })
        .or_else(|| {
            values(&expected.state, &played.state).map(|found| difference(Part::State, found))
        })
}

/// A place, what's there on each side, and what came before it.
type Found = (String, String, String, Vec<String>);

fn lists<T: PartialEq>(showdown: &[T], engine: &[T], show: impl Fn(&T) -> String) -> Option<Found> {
    let longest = showdown.len().max(engine.len());
    let at = (0..longest).find(|&i| showdown.get(i) != engine.get(i))?;
    let item = |list: &[T]| list.get(at).map_or_else(|| NOTHING.to_owned(), &show);
    let before: Vec<_> = showdown[..at].iter().map(&show).collect();
    Some((
        (at + 1).to_string(),
        item(showdown),
        item(engine),
        tail(&before),
    ))
}

fn tail(lines: &[String]) -> Vec<String> {
    lines[lines.len().saturating_sub(CONTEXT)..].to_vec()
}

/// Compares two values of the same type by their JSON, to get a path to the first
/// difference.
pub(crate) fn values<T: serde::Serialize>(showdown: &T, engine: &T) -> Option<Found> {
    let json = |value: &T| serde_json::to_value(value).expect("recordings can be written");
    let (path, showdown, engine) = json_difference(&json(showdown), &json(engine))?;
    Some((path, showdown, engine, Vec::new()))
}

fn json_difference(a: &Value, b: &Value) -> Option<(String, String, String)> {
    if a == b {
        return None;
    }
    let inside = |key: String, a: Option<&Value>, b: Option<&Value>| match (a, b) {
        (Some(a), Some(b)) => {
            json_difference(a, b).map(|(path, a, b)| (format!("/{key}{path}"), a, b))
        }
        (a, b) => {
            let show = |v: Option<&Value>| v.map_or_else(|| NOTHING.to_owned(), Value::to_string);
            Some((format!("/{key}"), show(a), show(b)))
        }
    };
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x
            .keys()
            .chain(y.keys().filter(|key| !x.contains_key(*key)))
            .find_map(|key| inside(key.clone(), x.get(key), y.get(key))),
        (Value::Array(x), Value::Array(y)) => {
            (0..x.len().max(y.len())).find_map(|i| inside(i.to_string(), x.get(i), y.get(i)))
        }
        _ => Some((String::new(), a.to_string(), b.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::tests::example;

    /// An engine that gets everything right: it repeats what Showdown did.
    fn perfect(step: &Step) -> Played {
        Played {
            rolls: step.rolls.clone(),
            unexpected_ties: Vec::new(),
            log: step.log.clone(),
            requests: step.requests.clone(),
            state: step.state.clone(),
        }
    }

    /// The last step of the example, where Pokémon attack.
    fn last() -> Step {
        example().1.steps.pop().unwrap()
    }

    fn found(change: impl FnOnce(&mut Played)) -> Difference {
        let expected = last();
        let mut played = perfect(&expected);
        change(&mut played);
        step(2, &expected, &played).expect("the change should be noticed")
    }

    #[test]
    fn the_same_steps_have_no_difference() {
        for (i, expected) in example().1.steps.iter().enumerate() {
            assert_eq!(step(i, expected, &perfect(expected)), None);
        }
    }

    #[test]
    fn a_changed_line_is_found() {
        let expected = last();
        let at = expected
            .log
            .iter()
            .position(|l| l.contains("-damage"))
            .unwrap();
        let difference = found(|played| played.log[at] = "|-miss|p1a: Garchomp".to_owned());
        assert_eq!(difference.part, Part::Log);
        assert_eq!(difference.place, (at + 1).to_string());
        assert_eq!(difference.showdown, expected.log[at]);
        assert_eq!(difference.engine, "|-miss|p1a: Garchomp");
        assert_eq!(difference.before.last(), Some(&expected.log[at - 1]));
    }

    #[test]
    fn missing_and_extra_lines_are_found() {
        let length = last().log.len();
        let missing = found(|played| drop(played.log.pop()));
        assert_eq!(
            (missing.part, missing.engine.as_str()),
            (Part::Log, NOTHING)
        );
        assert_eq!(missing.place, length.to_string());
        let extra = found(|played| played.log.push("|turn|9".to_owned()));
        assert_eq!((extra.part, extra.showdown.as_str()), (Part::Log, NOTHING));
        assert_eq!(extra.place, (length + 1).to_string());
    }

    #[test]
    fn a_roll_for_something_else_is_found_before_its_effect_on_the_log() {
        let difference = found(|played| {
            played.rolls[1].0 += 1;
            played.log.clear();
        });
        assert_eq!(difference.part, Part::Rolls);
        assert_eq!(difference.place, "2");
        let missing = found(|played| played.rolls.truncate(played.rolls.len() - 1));
        assert_eq!((missing.part, &*missing.engine), (Part::Rolls, NOTHING));
    }

    #[test]
    fn a_tie_showdown_didnt_have_is_found() {
        let tie = "t1:start:move-order".to_owned();
        let difference = found(|played| played.unexpected_ties.push(tie.clone()));
        assert_eq!((difference.part, difference.place), (Part::Ties, tie));
    }

    #[test]
    fn changes_to_requests_and_state_are_found_by_path() {
        let difference = found(|played| played.requests.p2["side"]["name"] = "Green".into());
        assert_eq!(difference.part, Part::Requests);
        assert_eq!(difference.place, "/p2/side/name");
        assert_eq!(difference.engine, "\"Green\"");

        let difference = found(|played| {
            let pokemon = played.state.sides[1].pokemon[0].as_mut().unwrap();
            pokemon.volatiles.insert("substitute".to_owned(), None);
        });
        assert_eq!(difference.part, Part::State);
        assert_eq!(difference.place, "/sides/1/pokemon/0/volatiles/substitute");
        assert_eq!(difference.showdown, NOTHING);
    }

    #[test]
    fn a_difference_is_shown_with_what_came_before() {
        let difference = Difference {
            step: Some(2),
            part: Part::Log,
            place: "7".to_owned(),
            showdown: "|-crit|p2a: Arcanine".to_owned(),
            engine: "|-damage|p2a: Arcanine|60/197".to_owned(),
            before: vec!["|move|p1a: Garchomp|Earthquake|p2a: Arcanine".to_owned()],
        };
        assert_eq!(
            difference.to_string(),
            "step 2, log 7\n              \
             |move|p1a: Garchomp|Earthquake|p2a: Arcanine\n    \
             showdown: |-crit|p2a: Arcanine\n    \
             engine:   |-damage|p2a: Arcanine|60/197"
        );
    }
}
