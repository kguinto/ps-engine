//! Checks that a step's trace holds every write it made: its changes, made again with
//! `BattleState::apply` on the state before the step, give the state after it.
//!
//! Each scenario, and each random battle if they're recorded, is played as the parity
//! check plays it, with the trace on. The states are compared as JSON, which is how a
//! state is saved, leaving out the only four things the trace doesn't record, since they
//! repeat what the step says elsewhere: the counts that name its rolls (`counts`), the
//! turn (`turn`, the `|turn|` line), how far the battle has got (`progress`) and the rest
//! of a turn waiting for a switch (`rest_of_turn`), which is where the step stopped. A
//! refused choice is no step, so it has no trace: the state it gives back is the next
//! step's state before.
//!
//! The random battles are in `.cache/`, recorded by `cargo xtask parity record`; without
//! them, as in CI's test job, only the scenarios are played, and CI's parity job runs this
//! again after recording them.
//!
//! Usage: `cargo test -p parity --locked --test trace_consistency`

use std::fmt::Write;

use parity::battle_files::BattleFiles;
use parity::check;
use parity::threads;
use ps_engine::{BattleState, StepError, TraceEvent};
use serde_json::Value;

/// The state's fields the trace leaves out.
const LEFT_OUT: [&str; 4] = ["counts", "turn", "progress", "rest_of_turn"];

/// A state as JSON, without what the trace leaves out.
fn recorded_part(state: &BattleState) -> Value {
    let mut value = serde_json::to_value(state).expect("a state can be saved");
    let fields = value.as_object_mut().expect("a state is an object");
    for field in LEFT_OUT {
        assert!(fields.remove(field).is_some(), "a state has `{field}`");
    }
    value
}

/// Where two values first differ, and how.
fn first_difference(path: &str, made: &Value, actual: &Value) -> Option<String> {
    match (made, actual) {
        (Value::Object(a), Value::Object(b)) => {
            let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
            keys.sort();
            keys.dedup();
            keys.into_iter().find_map(|key| {
                let path = format!("{path}.{key}");
                match (a.get(key), b.get(key)) {
                    (Some(a), Some(b)) => first_difference(&path, a, b),
                    (a, b) => Some(format!("{path}: {a:?} made, {b:?} after the step")),
                }
            })
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find_map(|(i, (a, b))| first_difference(&format!("{path}[{i}]"), a, b)),
        _ => (made != actual).then(|| format!("{path}: {made} made, {actual} after the step")),
    }
}

/// Plays a battle as the parity check does, checking each step's trace. Gives what went
/// wrong, and how many steps it checked.
fn check_battle(files: &BattleFiles, name: &str) -> (String, usize) {
    let (scenario, recording) = match files.load(name) {
        Ok(loaded) => loaded,
        Err(why) => return (format!("{name}: {why}\n"), 0),
    };
    let mut before = match check::set_up(&scenario) {
        Ok(state) => state,
        Err(why) => return (format!("{name}: {why}\n"), 0),
    };
    let mut problems = String::new();
    let mut steps = 0;
    check::check_seeing(&scenario, &recording, &mut |result| match result {
        Ok(output) => {
            steps += 1;
            let mut made = before.clone();
            for event in &output.trace {
                if let TraceEvent::Change { change, .. } = event {
                    made.apply(change);
                }
            }
            let difference = first_difference(
                "state",
                &recorded_part(&made),
                &recorded_part(&output.state),
            );
            if let Some(difference) = difference {
                writeln!(problems, "{name}, step {steps}: {difference}")
                    .expect("writing to a string works");
            }
            before = output.state.clone();
        }
        Err(stopped) => {
            if let StepError::UnavailableChoice(refused) = &stopped.error {
                before = refused.state.clone();
            }
        }
    });
    (problems, steps)
}

#[test]
fn each_steps_changes_make_the_state_after_it() {
    let files = BattleFiles::find().unwrap();
    let mut names: Vec<String> = files
        .scenarios()
        .unwrap()
        .iter()
        .map(|path| files.name(path))
        .collect();
    let random = files.random_files().unwrap();
    if random.is_none() {
        eprintln!("the random battles aren't recorded, so only the scenarios are played");
    }
    for path in random.unwrap_or_default() {
        let number = path.file_stem().unwrap_or_default().to_string_lossy();
        names.push(format!("random/{number}"));
    }
    let (problems, steps): (Vec<String>, Vec<usize>) =
        threads::each(&names, |name| check_battle(&files, name))
            .into_iter()
            .unzip();
    let problems = problems.concat();
    let steps: usize = steps.into_iter().sum();
    eprintln!("checked {steps} steps in {} battles", names.len());
    // The scenarios alone take hundreds of steps, so a handful means the battles weren't
    // played.
    assert!(steps > 500, "only {steps} steps were checked");
    let count = problems.lines().count();
    let first: Vec<&str> = problems.lines().take(40).collect();
    assert!(
        problems.is_empty(),
        "{count} steps' traces don't make the state after them; the first:\n{}",
        first.join("\n")
    );
}
