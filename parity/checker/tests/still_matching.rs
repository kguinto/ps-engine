//! The parity check as a test: fails, naming them, if any scenario that should match the
//! engine doesn't. It's for mutation testing, since cargo-mutants can only run `cargo test`
//! or `cargo nextest`, not `cargo xtask parity check`.
//!
//! Every scenario is played against its recording as the check plays it
//! ([`BattleFiles::check_scenario`]), and the results are compared as the check compares
//! them with the last status ([`Status::worse_than`]). What should match:
//!
//! - every scenario, unless `.cache/parity/status/status.json` was written and says it
//!   didn't match then. A scenario added since should match too. Without the status, as in
//!   a fresh checkout, that's every scenario, which is how `main` stands. cargo-mutants'
//!   copy takes `.cache/` with it, so it uses the local status if one was written. A stale
//!   status can only let more through, never fail more;
//! - as many random battles as the status says matched, or all of them without one. They're
//!   in `.cache/parity/random`, made by `cargo xtask parity record`; if they aren't there,
//!   they're skipped, and the test says so on its output.
//!
//! A scenario with no recording, or one out of date, fails too, as it does in the check.
//!
//! It's ignored by default, so the workspace's tests and CI's test jobs don't play every
//! recording twice: CI's parity job runs the check itself. `parity/README.md` has the
//! cargo-mutants command that uses it. Build it with the `parity` profile, as the check is,
//! or playing every battle takes several times longer.
//!
//! Usage: `cargo test -p parity --profile parity --locked --test still_matching --
//! --include-ignored --nocapture`

use parity::battle_files::BattleFiles;
use parity::disk::read_or_empty;
use parity::report::{Random, Status};
use parity::threads;
use parity::verdict::Verdict;

#[test]
#[ignore = "plays every recording, as `cargo xtask parity check` does: for cargo-mutants, \
            see parity/README.md"]
fn every_battle_that_should_match_still_does() {
    let files = BattleFiles::find().unwrap();
    let before: Status = read_or_empty(&files.repo.status()).unwrap();

    let paths = files.scenarios().unwrap();
    let outcomes = threads::each(&paths, |path| {
        (files.name(path), files.check_scenario(path))
    });
    let mut failures = Vec::new();
    let mut now = Status::default();
    for (name, outcome) in outcomes {
        match outcome {
            Ok(outcome) => {
                now.scenarios.insert(name, outcome.verdict.headline());
            }
            Err(why) => failures.push(format!("{name}: {why}")),
        }
    }

    // What should match: what the status says, and every scenario it doesn't know of.
    let mut expected = before.clone();
    for name in now.scenarios.keys() {
        expected
            .scenarios
            .entry(name.clone())
            .or_insert_with(|| Verdict::Match.headline());
    }

    let random = files.random().unwrap();
    if let Some(random) = &random {
        let outcomes: Vec<_> = random.iter().map(|(_, outcome)| outcome.clone()).collect();
        now.random = Random::new(&outcomes);
        if before.random.battles != now.random.battles {
            expected.random = Random {
                battles: now.random.battles,
                matched: now.random.battles,
                ..Random::default()
            };
        }
    } else {
        expected.random = Random::default();
    }

    let worse = now.worse_than(&expected);
    // `worse_than` says this as its last line, if it says it.
    let random_worse = worse
        .last()
        .is_some_and(|line| line.starts_with("random battles matched"));
    failures.extend(worse);
    if random_worse && let Some(random) = &random {
        // The status only counts them, so name those that don't match, to start from.
        let differing: Vec<_> = random
            .iter()
            .filter(|(_, outcome)| outcome.verdict != Verdict::Match)
            .map(|(name, outcome)| format!("random/{name}: {}", outcome.verdict.headline()))
            .collect();
        failures.push(format!(
            "the random battles that don't match:\n    {}",
            differing.join("\n    ")
        ));
    }
    assert!(
        failures.is_empty(),
        "of {} scenarios and the random battles, these should match and don't:\n  {}",
        paths.len(),
        failures.join("\n  ")
    );

    let random = random.map_or_else(
        || {
            "the random battles were skipped: run `cargo xtask parity record` to record them"
                .to_owned()
        },
        |random| {
            format!(
                "{} of {} random battles match",
                now.random.matched,
                random.len()
            )
        },
    );
    println!(
        "{} of {} scenarios match, as they should; {random}",
        now.matching().count(),
        paths.len()
    );
}
