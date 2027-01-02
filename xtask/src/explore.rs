//! Plays new random battles, beyond the fixed ones that `parity record` makes, to find
//! problems nobody thought to test, and saves one as a scenario to look into.
//!
//! `explore` records battles numbered from `--from` (1001 by default, just past the fixed
//! 1,000) with the harness's own `random` command, the same as the fixed ones, into
//! `.cache/parity/explore/battles/`, which it empties first. A battle's number is all
//! the harness makes it from, so the numbers are the run's only random input, and a run
//! with the same numbers plays the same battles. They're recorded in rounds, each shared
//! across one process per core. With `--minutes`, no round starts after the time is up,
//! so a run can stop early, and the report says which numbers it got to. Then the `parity`
//! program checks them on the engine, groups those that differ by their first difference,
//! and writes `report.md` and `report.json` beside the battles.
//!
//! The harness takes a `<part>` and `<parts>`, and records battles `part + 1`,
//! `part + 1 + parts` and so on, up to its count. A round from `lo` to `hi` gives process
//! `k` the part `lo - 1 + k`, which starts it at battle `lo + k`. `parity record` only
//! ever gives parts from 0, so this relies on the harness not checking that a part is
//! smaller than the number of parts.
//!
//! A battle the harness fails on, such as one that doesn't play back the same, costs only
//! that battle: the harness records the rest of its process's share, and the report lists
//! the numbers it has no battle for, with the harness's error in the output above it.
//! A battle the harness recorded but the engine's check can't read, or fails or panics on,
//! doesn't stop the rest either: the report lists it with the reason, and once the report
//! is written, the run fails.
//!
//! `keep` copies one of the battles into `parity/scenarios/` as a scenario, with the same
//! teams, seed and choices, for cutting down by hand.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::parity::{RANDOM_BATTLES, cores, in_parts};
use crate::{checker, harness, repo, showdown};

/// How many battles each process records in a round. Starting Node and loading Showdown
/// takes about as long as playing a few battles, so a round is long enough for that not
/// to matter, and short enough that a time limit isn't overrun by much.
const PER_PROCESS: u32 = 20;

/// What to play.
#[derive(Debug, PartialEq, Eq)]
struct Run {
    /// The first battle's number.
    first: u32,
    /// The last battle's number, if there's time.
    last: u32,
    /// When to stop starting rounds.
    limit: Option<Duration>,
}

const USAGE: &str = "usage: cargo xtask parity explore <count> [--from <number>] [--minutes <n>]";

impl Run {
    fn from_args(args: &[&str]) -> Result<Self, String> {
        let (count, mut options) = args.split_first().ok_or(USAGE)?;
        let count: u32 = count
            .parse()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("not a number of battles: {count}"))?;
        let fixed: u32 = RANDOM_BATTLES.parse().expect("a number");
        let (mut first, mut limit) = (fixed + 1, None);
        while let [option, value, rest @ ..] = options {
            let number: u32 = value
                .parse()
                .map_err(|_| format!("{option} takes a number, not {value}"))?;
            match *option {
                "--from" => first = number,
                "--minutes" => limit = Some(Duration::from_secs(u64::from(number) * 60)),
                _ => return Err(USAGE.to_owned()),
            }
            options = rest;
        }
        if !options.is_empty() {
            return Err(USAGE.to_owned());
        }
        if first <= fixed {
            return Err(format!(
                "battles 1 to {fixed} are the fixed ones `parity record` makes: start past them"
            ));
        }
        let last = first
            .checked_add(count - 1)
            .ok_or("the battles' numbers have to fit in 32 bits")?;
        Ok(Self { first, last, limit })
    }
}

/// Plays new random battles on Showdown and the engine, and reports how they differ.
pub fn explore(args: &[&str]) -> Result<(), String> {
    let run = Run::from_args(args)?;
    let versions = showdown::versions_json()?;
    let folder = repo().explored_battles();
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let to = folder.display().to_string();
    let start = Instant::now();
    let (mut next, mut played_to, mut failed) = (Some(run.first), None, false);
    while let Some(lo) = next.filter(|n| *n <= run.last)
        && run.limit.is_none_or(|limit| start.elapsed() < limit)
    {
        let processes = u32::try_from(cores()).unwrap_or(1);
        let hi = run.last.min(lo.saturating_add(processes * PER_PROCESS - 1));
        println!("random battles {lo} to {hi}");
        let processes = processes.min(hi - lo + 1);
        failed |= in_parts(processes as usize, |k, parts| {
            let part = (lo - 1 + u32::try_from(k).expect("few processes")).to_string();
            let (hi, parts) = (hi.to_string(), parts.to_string());
            harness::node("record", &["random", &versions, &hi, &to, &part, &parts])
        })
        .is_err();
        played_to = Some(hi);
        next = hi.checked_add(1);
    }
    if failed {
        println!("the harness failed on some battles: the report lists them");
    }
    let last = played_to.ok_or("no time to play any battles")?;
    let reports = repo().explored().display().to_string();
    let (first, last) = (run.first.to_string(), last.to_string());
    checker::run(&["explore", &to, &reports, &first, &last])
        .map_err(|()| "the new random battles couldn't all be checked: see above".to_owned())?;
    println!("{reports}/report.md");
    Ok(())
}

/// Saves a battle that `explore` played as a scenario, by its number and the scenario's
/// name, such as `attack/rocky-helmet-after-crit`.
pub fn keep(number: &str, name: &str) -> Result<(), String> {
    let battle = explored_battle(number)?;
    let scenario = repo().scenario(name);
    let (from, to) = (battle.display().to_string(), scenario.display().to_string());
    checker::run(&["keep", &from, &to]).map_err(|()| "the scenario wasn't saved".to_owned())?;
    println!("{to}\ncut it down by hand, then record it with `cargo xtask parity record {name}`");
    Ok(())
}

/// The file of a battle `explore` played, by its number.
fn explored_battle(number: &str) -> Result<PathBuf, String> {
    let wanted: u32 = number
        .parse()
        .map_err(|_| format!("not a battle's number: {number}"))?;
    let folder = repo().explored_battles();
    let missing =
        || format!("`parity explore` didn't play battle {wanted}, or its battles have gone since");
    let entries = fs::read_dir(&folder).map_err(|_| missing())?;
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        let is_it = path.extension().is_some_and(|e| e == "json")
            && path
                .file_stem()
                .and_then(|stem| stem.to_str()?.parse::<u32>().ok())
                == Some(wanted);
        if is_it {
            return Ok(path);
        }
    }
    Err(missing())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battles_start_past_the_fixed_ones_unless_told() {
        let run = |args: &[&str]| Run::from_args(args);
        assert_eq!(
            run(&["50"]),
            Ok(Run {
                first: 1001,
                last: 1050,
                limit: None
            })
        );
        assert_eq!(
            run(&["10", "--minutes", "2", "--from", "5000"]),
            Ok(Run {
                first: 5000,
                last: 5009,
                limit: Some(Duration::from_secs(120))
            })
        );
        assert!(
            run(&["10", "--from", "1000"])
                .unwrap_err()
                .contains("fixed")
        );
        assert!(run(&["0"]).is_err());
        assert!(run(&["10", "--from"]).is_err());
        assert!(run(&["10", "--seed", "3"]).is_err());
        assert!(run(&["2", "--from", &u32::MAX.to_string()]).is_err());
        assert_eq!(
            run(&["1", "--from", &u32::MAX.to_string()]).unwrap().last,
            u32::MAX
        );
    }
}
