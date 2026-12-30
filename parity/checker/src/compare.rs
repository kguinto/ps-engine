//! Finds the first thing that differs between a step on Showdown and the same step on
//! the engine.
//!
//! The parts are compared in order: the rolls and ties, then the log, the requests and
//! the state. The first part to go wrong usually says most about why. A [`Difference`]
//! names the part and where in it, such as a line of the log or a path into the
//! state, and has what came just before. `verdict.rs` turns it into text.
//!
//! Ties are checked by the names the engine looked them up under. A wrong name that
//! the recording also has would otherwise give the wrong order without a word, and
//! show only as a different log. So each name has to fit: Showdown has a tie under
//! it, of the same kind, settling every position the engine tied (or every effect, for
//! a tie between effects of one Pokémon), and the engine uses it once. That can't catch
//! a wrong name whose order happens to include everyone, such as an effect order of
//! every Pokémon in the battle. A tie under a name Showdown doesn't have takes numbers
//! meant for later rolls, so rolls and ties are taken in the order the engine made them.

use std::collections::BTreeSet;

use ps_engine::{EffectName, Position, RollId, RollValue};
use serde_json::Value as Json;

use crate::recording::{EffectOrders, Requests, Roll, Snapshot, Step};
use crate::verdict::{Difference, Part, Place, Value};

/// What the engine did in one step, in the form the recordings use.
#[derive(Clone, Debug)]
pub struct Played {
    /// The rolls it made from the list of numbers.
    pub rolls: Vec<Roll>,
    /// The ties it broke, in order, under the names it looked them up by.
    ///
    /// Only this direction is checked. Showdown breaks ties where the order can't
    /// matter, and the engine doesn't roll for those, so a tie only in the recording
    /// is expected.
    pub ties: Vec<Tie>,
    /// The raw log.
    pub log: Vec<String>,
    /// What it asked each side next.
    pub requests: Requests,
    /// The state afterwards.
    pub state: Snapshot,
}

/// A tie the engine broke.
#[derive(Clone, Debug)]
pub struct Tie {
    /// The name it looked the order up by.
    pub name: RollId,
    /// Every position that was tied, in any group.
    pub tied: Vec<Position>,
    /// For a tie between effects of one Pokémon, every effect that was tied, with its
    /// holder's position: positions alone can't tell them apart. Empty otherwise.
    pub effects: Vec<(Position, EffectName)>,
    /// How many of [`Played::rolls`] came before it.
    pub rolls_before: usize,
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
    let roll = lists(&expected.rolls, &played.rolls, |roll| Value::Roll(*roll));
    let tie = unfit_tie(expected, &played.ties);
    // A tie under a name Showdown doesn't have takes numbers meant for later rolls,
    // so whichever went wrong first is shown.
    match (roll, tie) {
        (Some((number, _)), Some((tie, name, found))) if tie.rolls_before < number => {
            return Some(difference(Part::Tie(name), found));
        }
        // A wrong log line is easier to understand than the wrong rolls behind it, so
        // when rolls differ, show how far the log agreed.
        (Some((number, mut found)), _) => {
            let same = expected.log.iter().zip(&played.log);
            let same = same.take_while(|(a, b)| a == b).count();
            found.before = tail(&expected.log[..same]);
            return Some(difference(Part::Roll(number), found));
        }
        (None, Some((_, name, found))) => return Some(difference(Part::Tie(name), found)),
        (None, None) => {}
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
    state(&expected.state, &played.state).map(|(path, found)| difference(Part::State(path), found))
}

/// Compares the state, leaving the numbers of effects' states until the rest matches: a
/// missing condition says more than the number it would have had.
fn state(showdown: &Snapshot, engine: &Snapshot) -> Option<(String, Found)> {
    let rest = |snapshot: &Snapshot| Snapshot {
        orders: EffectOrders::default(),
        ..snapshot.clone()
    };
    values(&rest(showdown), &rest(engine)).or_else(|| {
        values(&showdown.orders, &engine.orders)
            .map(|(path, found)| (format!("/orders{path}"), found))
    })
}

/// The first tie whose name doesn't fit what Showdown has under it.
fn unfit_tie<'a>(expected: &Step, ties: &'a [Tie]) -> Option<(&'a Tie, String, Found)> {
    let mut used = BTreeSet::new();
    ties.iter().find_map(|tie| {
        let first = used.insert(tie.name);
        let showdown = match expected.named.get(&tie.name) {
            _ if !first => "one tie".to_owned(),
            None => "no tie".to_owned(),
            Some(RollValue::Order(order))
                if tie.effects.is_empty() && tie.tied.iter().all(|p| order.contains(p)) =>
            {
                return None;
            }
            Some(RollValue::EffectOrder(order))
                if !tie.effects.is_empty() && tie.effects.iter().all(|e| order.contains(e)) =>
            {
                return None;
            }
            Some(RollValue::Order(order)) => format!("an order of {}", list(order)),
            Some(other) => format!(
                "{}, not an order of positions",
                serde_json::to_string(other).expect("roll values can be written")
            ),
        };
        let between = list(&tie.tied);
        let engine = if first {
            format!("a tie between {between}")
        } else {
            format!("a second tie, between {between}")
        };
        let found = Found {
            showdown: Value::Text(showdown),
            engine: Value::Text(engine),
            before: Vec::new(),
        };
        Some((tie, tie.name.to_string(), found))
    })
}

fn list(positions: &[Position]) -> String {
    let names: Vec<_> = positions.iter().map(ToString::to_string).collect();
    names.join(", ")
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
    use std::collections::BTreeMap;

    use super::*;
    use crate::recording::tests::example;

    /// An engine that gets everything right: it repeats what Showdown did.
    pub(crate) fn perfect(step: &Step) -> Played {
        Played {
            rolls: step.rolls.clone(),
            ties: Vec::new(),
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

    fn tie(name: &str, tied: &[Position]) -> Tie {
        Tie {
            name: name.parse().unwrap(),
            tied: tied.to_vec(),
            effects: Vec::new(),
            rolls_before: 0,
        }
    }

    /// Finds a difference in the ties of a step that has one named order.
    fn tie_found(named: (&str, RollValue), ties: &[Tie]) -> Option<Difference> {
        let mut expected = last();
        expected.named = [(named.0.parse().unwrap(), named.1)].into();
        let mut played = perfect(&expected);
        played.ties = ties.to_vec();
        step(2, &expected, &played)
    }

    const NAME: &str = "t1:start:move-order";
    const OTHER: &str = "t1:after-p1a:move-order";

    fn order() -> RollValue {
        RollValue::Order(vec![Position::P2A, Position::P1A, Position::P1B])
    }

    #[test]
    fn a_tie_that_fits_its_name_is_no_difference() {
        let ties = [tie(NAME, &[Position::P1A, Position::P2A])];
        assert_eq!(tie_found((NAME, order()), &ties), None);
    }

    #[test]
    fn a_tie_between_one_pokemons_effects_fits_an_effect_order_only() {
        let name = "t1:p1a:phantomforce:move-aborted:effect-order";
        let effect = |id: &str| (Position::P1A, EffectName::new(id).unwrap());
        let effects = vec![effect("charge"), effect("twoturnmove")];
        let mut between = tie(name, &[Position::P1A, Position::P1A]);
        between.effects.clone_from(&effects);
        let ties = [between];
        let named = RollValue::EffectOrder(effects.into_iter().rev().collect());
        assert_eq!(tie_found((name, named), &ties), None);
        let positions = RollValue::Order(vec![Position::P1A]);
        assert!(tie_found((name, positions), &ties).is_some());
    }

    #[test]
    fn a_tie_showdown_didnt_have_is_found() {
        let ties = [tie(OTHER, &[Position::P1A, Position::P2A])];
        let difference = tie_found((NAME, order()), &ties).unwrap();
        assert_eq!(difference.place, at(Part::Tie(OTHER.to_owned())));
        assert_eq!(difference.showdown, text("no tie"));
        assert_eq!(difference.engine, text("a tie between p1a, p2a"));
    }

    #[test]
    fn a_tie_with_someone_showdown_didnt_order_is_found() {
        let ties = [tie(NAME, &[Position::P1A, Position::P2B])];
        let difference = tie_found((NAME, order()), &ties).unwrap();
        assert_eq!(difference.place, at(Part::Tie(NAME.to_owned())));
        assert_eq!(difference.showdown, text("an order of p2a, p1a, p1b"));
        assert_eq!(difference.engine, text("a tie between p1a, p2b"));
    }

    #[test]
    fn a_name_used_twice_is_found() {
        let ties = [
            tie(NAME, &[Position::P1A, Position::P2A]),
            tie(NAME, &[Position::P1A, Position::P1B]),
        ];
        let difference = tie_found((NAME, order()), &ties).unwrap();
        assert_eq!(difference.place, at(Part::Tie(NAME.to_owned())));
        assert_eq!(difference.showdown, text("one tie"));
        assert_eq!(difference.engine, text("a second tie, between p1a, p1b"));
    }

    #[test]
    fn a_wrong_tie_is_found_before_the_rolls_after_it() {
        let found = |rolls_before| {
            let mut expected = last();
            expected.named = BTreeMap::new();
            let mut played = perfect(&expected);
            played.rolls[1].0 += 1;
            let mut tie = tie(NAME, &[Position::P1A, Position::P2A]);
            tie.rolls_before = rolls_before;
            played.ties = vec![tie];
            step(2, &expected, &played).unwrap().place
        };
        assert_eq!(found(1), at(Part::Tie(NAME.to_owned())));
        assert_eq!(found(2), at(Part::Roll(2)));
    }

    #[test]
    fn a_name_for_another_kind_of_roll_is_found() {
        let ties = [tie(NAME, &[Position::P1A, Position::P2A])];
        let difference = tie_found((NAME, RollValue::Happens(true)), &ties).unwrap();
        assert_eq!(
            difference.showdown,
            text("{\"happens\":true}, not an order of positions")
        );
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

    #[test]
    fn a_wrong_or_extra_disguise_is_found() {
        let path = at(Part::State("/sides/1/pokemon/0/illusion".to_owned()));

        let mut expected = last();
        expected.state.sides[1].pokemon[0]
            .as_mut()
            .unwrap()
            .illusion = Some(2);
        let mut played = perfect(&expected);
        played.state.sides[1].pokemon[0].as_mut().unwrap().illusion = Some(1);
        let difference = step(2, &expected, &played).unwrap();
        assert_eq!(difference.place, path);
        assert_eq!(
            (difference.showdown, difference.engine),
            (text("2"), text("1"))
        );

        let difference = found(|played| {
            played.state.sides[1].pokemon[0].as_mut().unwrap().illusion = Some(1);
        });
        assert_eq!(difference.place, path);
        assert_eq!(
            (difference.showdown, difference.engine),
            (Value::Nothing, text("1"))
        );
    }

    #[test]
    fn missing_extra_and_different_start_numbers_are_found() {
        let difference = found(|played| {
            let orders = played.state.orders.sides[0].pokemon[0].as_mut().unwrap();
            orders.volatiles.insert("substitute".to_owned(), 7);
        });
        let path = "/orders/sides/0/pokemon/0/volatiles/substitute";
        assert_eq!(difference.place, at(Part::State(path.to_owned())));
        assert_eq!(
            (difference.showdown, difference.engine),
            (Value::Nothing, text("7"))
        );

        let difference = found(|played| played.state.orders.sides[1].pokemon[0] = None);
        assert_eq!(
            difference.place,
            at(Part::State("/orders/sides/1/pokemon/0".to_owned()))
        );
        assert_eq!(difference.engine, text("null"));

        let difference = found(|played| {
            let orders = played.state.orders.sides[1].pokemon[0].as_mut().unwrap();
            orders.ability += 1;
        });
        let path = "/orders/sides/1/pokemon/0/ability";
        assert_eq!(difference.place, at(Part::State(path.to_owned())));
    }

    #[test]
    fn the_rest_of_the_state_is_shown_before_start_numbers() {
        let difference = found(|played| {
            played.state.orders.weather += 1;
            played.state.turn += 1;
        });
        assert_eq!(difference.place, at(Part::State("/turn".to_owned())));
    }
}
