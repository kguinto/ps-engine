//! Fingerprints of what the engine gives back for every battle, so that two runs can be
//! compared: `cargo xtask parity fingerprint`.
//!
//! The engine has to give the same output for the same input, in any process and on any
//! machine. A result that depended on the order of a `HashMap`, whose hashing is seeded
//! afresh in each process, or on the size of `usize`, which is 32 bits in WebAssembly,
//! could still match Showdown on the machine CI checks it on. So each battle is played as
//! the parity check plays it, and everything the engine gives back is hashed: each step it
//! takes, with its log, rolls and the whole state after it, each refused choice it's tried
//! with, and the check's outcome. Runs in separate processes, or on other machines, are
//! then compared by their files.
//!
//! The hash is of the values' `Debug` text. That depends only on the source, the Rust
//! version and the values, not on the machine, so CI compares Linux with WebAssembly
//! built from the same commit, and other machines can be compared the same way. It can
//! change with the source, so it's never kept. If a value's `Debug` text ever showed a
//! pointer, or anything else that differs by machine, it would show up here as a
//! difference that isn't one. It covers every scenario, and the random battles if
//! they're recorded. A battle that's in one file but not the other is a difference too.

use std::collections::BTreeMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::battle_files::{BattleFiles, hex};
use crate::check;
use crate::disk::{read, write_file};
use crate::recording::{Recording, Scenario};
use crate::threads;

/// A fingerprint for each battle, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fingerprints(pub BTreeMap<String, String>);

impl Fingerprints {
    /// Plays every scenario, and every random battle if they're recorded.
    ///
    /// # Errors
    ///
    /// If a battle can't be read, or its recording is out of date.
    pub fn of_every_battle(files: &BattleFiles) -> Result<Self, String> {
        let mut names: Vec<String> = files
            .scenarios()?
            .iter()
            .map(|path| files.name(path))
            .collect();
        for path in files.random_files()?.unwrap_or_default() {
            let number = path.file_stem().unwrap_or_default().to_string_lossy();
            names.push(format!("random/{number}"));
        }
        let one = |name: &String| -> Result<(String, String), String> {
            let (scenario, recording) = files.load(name).map_err(|why| format!("{name}: {why}"))?;
            Ok((name.clone(), of(&scenario, &recording)))
        };
        threads::each(&names, one)
            .into_iter()
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Reads them from a file [`write`](Self::write) wrote.
    ///
    /// # Errors
    ///
    /// If it can't be read, or a line isn't a name and a fingerprint.
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = read(path)?;
        text.lines()
            .filter(|line| !line.is_empty())
            .map(|line| {
                let (name, print) = line
                    .split_once(' ')
                    .ok_or_else(|| format!("{}: not a fingerprint: {line}", path.display()))?;
                Ok((name.to_owned(), print.to_owned()))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Writes them to a file, a battle on each line.
    ///
    /// # Errors
    ///
    /// If it can't be written.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let lines: Vec<String> = self
            .0
            .iter()
            .map(|(name, print)| format!("{name} {print}"))
            .collect();
        let text = lines.join("\n") + "\n";
        write_file(path, &text)
    }

    /// The battles that differ from `other`, each with how.
    #[must_use]
    pub fn differences(&self, other: &Self) -> Vec<String> {
        let mut found = Vec::new();
        for (name, print) in &self.0 {
            match other.0.get(name) {
                Some(theirs) if theirs == print => {}
                Some(_) => found.push(format!("{name}: the engine gave something else")),
                None => found.push(format!("{name}: only in this run")),
            }
        }
        for name in other.0.keys().filter(|name| !self.0.contains_key(*name)) {
            found.push(format!("{name}: only in the other run"));
        }
        found
    }
}

/// The most differences [`describe`] lists.
const SHOWN: usize = 20;

/// What to say when a run's fingerprints differ from `other`'s: the first few battles, and
/// that there are more.
#[must_use]
pub fn describe(differences: &[String], other: &Path) -> String {
    let mut why = format!(
        "{} battles differ from {}:\n  {}",
        differences.len(),
        other.display(),
        differences[..differences.len().min(SHOWN)].join("\n  ")
    );
    if differences.len() > SHOWN {
        why.push_str("\n  …");
    }
    why
}

/// Plays a battle as the parity check does, and hashes everything the engine gives back.
#[must_use]
pub fn of(scenario: &Scenario, recording: &Recording) -> String {
    let mut hasher = Sha256::new();
    let outcome = check::check_seeing(scenario, recording, &mut |result| {
        hasher.update(format!("{result:?}\n"));
    });
    hasher.update(format!("{outcome:?}"));
    hex(&hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::tests::example;

    #[test]
    fn the_same_battle_gives_the_same_fingerprint() {
        let (scenario, recording) = example();
        assert_eq!(of(&scenario, &recording), of(&scenario, &recording));
    }

    #[test]
    fn another_battle_gives_another_fingerprint() {
        let (scenario, mut recording) = example();
        let before = of(&scenario, &recording);
        recording.steps[0].choices.p1 = Some("team 21".to_owned());
        assert_ne!(of(&scenario, &recording), before);
    }

    #[test]
    fn differences_name_each_battle() {
        let prints = |pairs: &[(&str, &str)]| {
            Fingerprints(
                pairs
                    .iter()
                    .map(|(name, print)| ((*name).to_owned(), (*print).to_owned()))
                    .collect(),
            )
        };
        let ours = prints(&[("a", "1"), ("b", "2"), ("c", "3")]);
        let theirs = prints(&[("a", "1"), ("b", "9"), ("d", "4")]);
        assert!(ours.differences(&ours).is_empty());
        assert_eq!(
            ours.differences(&theirs),
            [
                "b: the engine gave something else",
                "c: only in this run",
                "d: only in the other run"
            ]
        );
    }

    #[test]
    fn at_most_20_differences_are_listed_then_dots() {
        let other = Path::new("other.txt");
        let names = |count: usize| -> Vec<String> {
            (0..count).map(|n| format!("random/{n:04}: only")).collect()
        };
        let twenty = describe(&names(20), other);
        assert!(twenty.starts_with("20 battles differ from other.txt:\n  random/0000: only"));
        assert!(twenty.ends_with("random/0019: only"), "{twenty}");
        let more = describe(&names(25), other);
        assert!(more.starts_with("25 battles differ"));
        assert!(more.contains("random/0019: only") && !more.contains("random/0020"));
        assert!(more.ends_with("\n  …"), "{more}");
    }

    #[test]
    fn they_are_read_as_they_were_written() {
        let folder = crate::site::tests::Folder::new("fingerprints");
        let path = folder.0.join("prints.txt");
        let mut prints = Fingerprints::default();
        prints.0.insert("turn/example".to_owned(), "abc".to_owned());
        prints.0.insert("random/0001".to_owned(), "def".to_owned());
        prints.write(&path).unwrap();
        assert_eq!(Fingerprints::read(&path).unwrap(), prints);
    }
}
