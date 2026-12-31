//! Checks the new random battles that `cargo xtask parity explore` played, one file each,
//! for its report ([`explore_report`](crate::explore_report)).
//!
//! A night's run plays thousands of battles, so one that can't be checked mustn't lose the
//! rest. A battle whose file can't be read, whose check returns an error, or whose check
//! panics is set aside as [`NotChecked`], with the reason, and every other battle is
//! checked as usual. The caller writes the report, then fails if anything was set aside.
//!
//! A panic is caught with [`std::panic::catch_unwind`], around one battle's check. That's
//! sound here because a check shares nothing that a panic could leave half changed: each
//! builds its own engine, and what it reads from [`BattleFiles`] and the game data isn't
//! changed by checking. The panic's message is still printed where it happens, with its
//! place in the code, by Rust's usual hook. Catching only works where panics unwind: as
//! WebAssembly they abort, but `explore` runs natively.
//!
//! The battles are named by their numbers, as the harness saves them. A file whose name
//! isn't a number isn't a battle `explore` played, which only happens if the folder isn't
//! the one it wrote, so that stops the whole check rather than being reported.

use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use crate::battle_files::{BattleFiles, read_battle};
use crate::explore_report::{NotChecked, Played};
use crate::threads;

/// Checks every battle in `paths`, sharing them across threads, and gives those it
/// checked and those it couldn't, each in `paths`' order.
///
/// # Errors
///
/// If a file's name isn't a battle's number.
pub fn check_all(
    files: &BattleFiles,
    paths: &[PathBuf],
) -> Result<(Vec<Played>, Vec<NotChecked>), String> {
    check_each(paths, |number, path| check_one(files, number, path))
}

/// Reads and checks one battle. An error reading it leaves out the file's path, as the
/// report names the battle by its number.
fn check_one(files: &BattleFiles, number: u32, path: &Path) -> Result<Played, String> {
    let (scenario, recording) = read_battle(path).map_err(|error| {
        let prefix = format!("{}: ", path.display());
        error
            .strip_prefix(&prefix)
            .map_or(error.clone(), str::to_owned)
    })?;
    let outcome = files.check(&scenario, &recording)?;
    Ok(Played {
        number,
        seed: scenario.seed,
        steps: recording.steps.len(),
        verdict: outcome.verdict,
        step: outcome.step,
    })
}

/// Does `check` on each battle, by its number and file, setting aside each that returns
/// an error or panics.
fn check_each(
    paths: &[PathBuf],
    check: impl Fn(u32, &Path) -> Result<Played, String> + Sync,
) -> Result<(Vec<Played>, Vec<NotChecked>), String> {
    let numbered = paths
        .iter()
        .map(|path| Ok((number(path)?, path.as_path())))
        .collect::<Result<Vec<_>, String>>()?;
    let results = threads::each(&numbered, |&(number, path)| {
        // The module doc says why it's sound to catch a panic here.
        panic::catch_unwind(AssertUnwindSafe(|| check(number, path)))
            .unwrap_or_else(|payload| Err(format!("the check panicked: {}", message(&*payload))))
            .map_err(|reason| NotChecked { number, reason })
    });
    let (mut played, mut not_checked) = (Vec::new(), Vec::new());
    for result in results {
        match result {
            Ok(battle) => played.push(battle),
            Err(battle) => not_checked.push(battle),
        }
    }
    Ok((played, not_checked))
}

/// A battle's number, from its file's name.
fn number(path: &Path) -> Result<u32, String> {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.parse().ok())
        .ok_or_else(|| format!("{}: not named by a battle's number", path.display()))
}

/// What a panic said, if it said it as text, as `panic!` does.
fn message(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::Verdict;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names
            .iter()
            .map(|name| Path::new("battles").join(name))
            .collect()
    }

    /// Matches every battle except 1003, which it can't read, and 1005, which panics.
    fn check(number: u32, _: &Path) -> Result<Played, String> {
        match number {
            1003 => Err("not a position such as p1a: \"p2c\"".to_owned()),
            1005 => panic!("battle {number} went wrong"),
            _ => Ok(Played {
                number,
                seed: String::new(),
                steps: 1,
                verdict: Verdict::Match,
                step: None,
            }),
        }
    }

    #[test]
    fn a_battle_that_cant_be_checked_doesnt_stop_the_rest() {
        let names = [
            "1001.json",
            "1003.json",
            "1004.json",
            "1005.json",
            "1006.json",
        ];
        let (played, not_checked) = check_each(&paths(&names), check).unwrap();
        let numbers: Vec<u32> = played.iter().map(|b| b.number).collect();
        assert_eq!(numbers, [1001, 1004, 1006]);
        assert_eq!(
            not_checked,
            [
                NotChecked {
                    number: 1003,
                    reason: "not a position such as p1a: \"p2c\"".to_owned(),
                },
                NotChecked {
                    number: 1005,
                    reason: "the check panicked: battle 1005 went wrong".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn a_number_padded_with_zeros_is_read() {
        let (played, _) = check_each(&paths(&["0001007.json"]), check).unwrap();
        assert_eq!(played[0].number, 1007);
    }

    #[test]
    fn a_file_not_named_by_a_number_stops_the_check() {
        let error = check_each(&paths(&["1001.json", "notes.json"]), check).unwrap_err();
        assert!(
            error.ends_with("notes.json: not named by a battle's number"),
            "{error}"
        );
    }

    #[test]
    fn a_panic_without_text_says_so() {
        let payload = panic::catch_unwind(|| panic::panic_any(7)).unwrap_err();
        assert_eq!(message(&*payload), "no message");
    }
}
