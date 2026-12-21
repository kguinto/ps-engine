//! Finds the first thing that differs between a step on Showdown and the same step on
//! the engine.
//!
//! The parts are compared in order: the rolls, then ties, the log, the requests and
//! the state. The first part to go wrong usually says most about why. A [`Difference`]
//! names the part and where in it, such as a line of the log or a path into the
//! state, and has what came just before. `verdict.rs` turns it into text.

use serde_json::Value as Json;

use crate::recording::{Requests, Roll, Snapshot, Step};
use crate::verdict::{Difference, Part, Place, Value};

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

/// How many lines to show before a difference.
const CONTEXT: usize = 4;

/// Compares one step. `index` is only used for saying where a difference is.
#[must_use]
pub fn step(index: usize, expected: &Step, played: &Played) -> Option<Difference> {
    let difference = |part, found: Found| Difference {
        place: Place::Step { index, part },
        showdown: found.showdown,
        engine: found.engine,
        before: found.before,
    };
    // A wrong log line is easier to understand than the wrong rolls behind it, so when
    // rolls differ, show how far the log agreed.
    if let Some((number, mut found)) =
        lists(&expected.rolls, &played.rolls, |roll| Value::Roll(*roll))
    {
        let same = expected.log.iter().zip(&played.log);
        let same = same.take_while(|(a, b)| a == b).count();
        found.before = tail(&expected.log[..same]);
        return Some(difference(Part::Roll(number), found));
    }
    if let Some(tie) = played.unexpected_ties.first() {
        let found = Found {
            showdown: Value::Text("no tie".to_owned()),
            engine: Value::Text("a tie".to_owned()),
            before: Vec::new(),
        };
        return Some(difference(Part::Tie(tie.clone()), found));
    }
    if let Some((number, mut found)) =
        lists(&expected.log, &played.log, |line| Value::Text(line.clone()))
    {
        found.before = tail(&expected.log[..number - 1]);
        return Some(difference(Part::Line(number), found));
    }
    if let Some((path, found)) = values(&expected.requests, &played.requests) {
        return Some(difference(Part::Requests(path), found));
    }
    values(&expected.state, &played.state).map(|(path, found)| difference(Part::State(path), found))
}

/// What's on each side of a difference, and what came before it.
pub(crate) struct Found {
    pub(crate) showdown: Value,
    pub(crate) engine: Value,
    pub(crate) before: Vec<String>,
}

/// The first place, from 1, where two lists differ.
fn lists<T: PartialEq>(
    showdown: &[T],
    engine: &[T],
    show: impl Fn(&T) -> Value,
) -> Option<(usize, Found)> {
    let longest = showdown.len().max(engine.len());
    let at = (0..longest).find(|&i| showdown.get(i) != engine.get(i))?;
    let item = |list: &[T]| list.get(at).map_or(Value::Nothing, &show);
    let found = Found {
        showdown: item(showdown),
        engine: item(engine),
        before: Vec::new(),
    };
    Some((at + 1, found))
}

fn tail(lines: &[String]) -> Vec<String> {
    lines[lines.len().saturating_sub(CONTEXT)..].to_vec()
}

/// Compares two values of the same type by their JSON, to get a path to the first
/// difference.
pub(crate) fn values<T: serde::Serialize>(showdown: &T, engine: &T) -> Option<(String, Found)> {
    let json = |value: &T| serde_json::to_value(value).expect("recordings can be written");
    let (path, showdown, engine) = json_difference(&json(showdown), &json(engine))?;
    let found = Found {
        showdown,
        engine,
        before: Vec::new(),
    };
    Some((path, found))
}

fn json_difference(a: &Json, b: &Json) -> Option<(String, Value, Value)> {
    if a == b {
        return None;
    }
    let show = |value: &Json| Value::Text(value.to_string());
    let inside = |key: String, a: Option<&Json>, b: Option<&Json>| match (a, b) {
        (Some(a), Some(b)) => {
            json_difference(a, b).map(|(path, a, b)| (format!("/{key}{path}"), a, b))
        }
        (a, b) => {
            let show = |value: Option<&Json>| value.map_or(Value::Nothing, show);
            Some((format!("/{key}"), show(a), show(b)))
        }
    };
    match (a, b) {
        (Json::Object(x), Json::Object(y)) => x
            .keys()
            .chain(y.keys().filter(|key| !x.contains_key(*key)))
            .find_map(|key| inside(key.clone(), x.get(key), y.get(key))),
        (Json::Array(x), Json::Array(y)) => {
            (0..x.len().max(y.len())).find_map(|i| inside(i.to_string(), x.get(i), y.get(i)))
        }
        _ => Some((String::new(), show(a), show(b))),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::recording::tests::example;

    /// An engine that gets everything right: it repeats what Showdown did.
    pub(crate) fn perfect(step: &Step) -> Played {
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

    fn text(text: &str) -> Value {
        Value::Text(text.to_owned())
    }

    /// Where a difference is in the step that [`found`] compares.
    fn at(part: Part) -> Place {
        Place::Step { index: 2, part }
    }

    #[test]
    fn a_changed_line_is_found() {
        let expected = last();
        let line = expected
            .log
            .iter()
            .position(|l| l.contains("-damage"))
            .unwrap();
        let difference = found(|played| played.log[line] = "|-miss|p1a: Garchomp".to_owned());
        assert_eq!(difference.place, at(Part::Line(line + 1)));
        assert_eq!(difference.showdown, text(&expected.log[line]));
        assert_eq!(difference.engine, text("|-miss|p1a: Garchomp"));
        let before = &expected.log[line.saturating_sub(CONTEXT)..line];
        assert_eq!(difference.before, before);
    }

    #[test]
    fn missing_and_extra_lines_are_found() {
        let length = last().log.len();
        let missing = found(|played| drop(played.log.pop()));
        assert_eq!(missing.place, at(Part::Line(length)));
        assert_eq!(missing.engine, Value::Nothing);
        let extra = found(|played| played.log.push("|turn|9".to_owned()));
        assert_eq!(extra.place, at(Part::Line(length + 1)));
        assert_eq!(extra.showdown, Value::Nothing);
    }

    #[test]
    fn a_roll_for_something_else_is_found_before_its_effect_on_the_log() {
        let expected = last();
        let difference = found(|played| {
            played.rolls[1].0 += 1;
            played.log.truncate(1);
        });
        assert_eq!(difference.place, at(Part::Roll(2)));
        assert_eq!(difference.showdown, Value::Roll(expected.rolls[1]));
        // How far the log agreed, not the rolls before it.
        assert_eq!(difference.before, expected.log[..1]);
        let missing = found(|played| played.rolls.truncate(played.rolls.len() - 1));
        assert_eq!(missing.place, at(Part::Roll(expected.rolls.len())));
        assert_eq!(missing.engine, Value::Nothing);
    }

    #[test]
    fn a_tie_showdown_didnt_have_is_found() {
        let tie = "t1:start:move-order".to_owned();
        let difference = found(|played| played.unexpected_ties.push(tie.clone()));
        assert_eq!(difference.place, at(Part::Tie(tie)));
    }

    #[test]
    fn changes_to_requests_and_state_are_found_by_path() {
        let difference = found(|played| played.requests.p2["side"]["name"] = "Green".into());
        assert_eq!(
            difference.place,
            at(Part::Requests("/p2/side/name".to_owned()))
        );
        assert_eq!(difference.engine, text("\"Green\""));

        let difference = found(|played| {
            let pokemon = played.state.sides[1].pokemon[0].as_mut().unwrap();
            pokemon.volatiles.insert("substitute".to_owned(), None);
        });
        let path = "/sides/1/pokemon/0/volatiles/substitute";
        assert_eq!(difference.place, at(Part::State(path.to_owned())));
        assert_eq!(difference.showdown, Value::Nothing);
    }
}
