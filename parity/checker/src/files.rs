//! Finds and reads what the checker works on: scenarios, their recordings, the random
//! battles in `.cache/`, and the Showdown commit for each patch. It also has the
//! reading and writing of files that the `parity` program's commands share.
//!
//! A scenario only counts as loaded if its recording is up to date: made from the
//! scenario as it is now, on the Showdown its patch uses. Otherwise it's an error
//! saying to record it again.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::check::{self, Outcome};
use crate::recording::{Recording, Scenario};

/// Where everything is.
pub struct Files {
    /// The top of the repo.
    pub root: PathBuf,
    /// The Showdown commit for each patch.
    commits: BTreeMap<String, String>,
}

/// A random battle, as the harness saves it.
#[derive(Deserialize)]
struct Battle {
    scenario: Scenario,
    recording: Recording,
}

impl Files {
    /// Finds the repo this was built in, and reads which Showdown each patch uses.
    ///
    /// # Errors
    ///
    /// If `parity/versions.toml` can't be read.
    pub fn find() -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Version {
            commit: String,
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = read(&root.join("parity/versions.toml"))?;
        let commits: BTreeMap<String, Version> =
            toml::from_str(&text).map_err(|e| format!("versions.toml: {e}"))?;
        let commits = commits.into_iter().map(|(p, v)| (p, v.commit)).collect();
        Ok(Self { root, commits })
    }

    /// Every scenario in the repo, in order.
    ///
    /// # Errors
    ///
    /// If the folder can't be read.
    pub fn scenarios(&self) -> Result<Vec<PathBuf>, String> {
        json_files(&self.root.join("parity/scenarios"))
    }

    /// Recordings whose scenario is gone, by the scenario's name.
    ///
    /// # Errors
    ///
    /// If the folder can't be read.
    pub fn orphans(&self) -> Result<Vec<String>, String> {
        let recordings = self.root.join("parity/recordings");
        let scenarios = self.root.join("parity/scenarios");
        Ok(json_files(&recordings)?
            .into_iter()
            .filter_map(|path| path.strip_prefix(&recordings).ok().map(Path::to_path_buf))
            .filter(|name| !scenarios.join(name).exists())
            .map(|name| name.with_extension("").display().to_string())
            .collect())
    }

    /// `turn/leftovers-fastest-first` for `parity/scenarios/turn/leftovers-fastest-first.json`.
    #[must_use]
    pub fn name(&self, path: &Path) -> String {
        path.strip_prefix(self.root.join("parity/scenarios"))
            .unwrap_or(path)
            .with_extension("")
            .display()
            .to_string()
    }

    /// Checks the scenario in a file.
    ///
    /// # Errors
    ///
    /// If it can't be read, or its recording is missing or out of date.
    pub fn check_scenario(&self, path: &Path) -> Result<Outcome, String> {
        let (scenario, recording) = self.scenario(path)?;
        self.check(&scenario, &recording)
    }

    /// A scenario and its recording, which has to be up to date.
    fn scenario(&self, path: &Path) -> Result<(Scenario, Recording), String> {
        let text = read(path)?;
        let scenario: Scenario = parse_json(path, &text)?;
        let file = self
            .root
            .join("parity/recordings")
            .join(self.name(path) + ".json");
        if !file.exists() {
            return Err("not recorded yet: run `cargo xtask parity record`".to_owned());
        }
        let recording: Recording = read_json(&file)?;
        if recording.scenario != hash(&text) {
            return Err(
                "changed since it was recorded: run `cargo xtask parity record`".to_owned(),
            );
        }
        Ok((scenario, recording))
    }

    /// A scenario by name, or a random battle such as `random/0279`, with its
    /// recording.
    ///
    /// # Errors
    ///
    /// If there's none by that name, or its recording is missing or out of date.
    pub fn load(&self, name: &str) -> Result<(Scenario, Recording), String> {
        if let Some(number) = name.strip_prefix("random/") {
            let path = self
                .root
                .join(".cache/parity/random")
                .join(format!("{number}.json"));
            if !path.exists() {
                return Err(format!(
                    "there's no random battle {number}: run `cargo xtask parity record`"
                ));
            }
            let battle: Battle = read_json(&path)?;
            return Ok((battle.scenario, battle.recording));
        }
        let path = self
            .root
            .join("parity/scenarios")
            .join(format!("{name}.json"));
        if !path.exists() {
            return Err(format!("there's no scenario {name}"));
        }
        self.scenario(&path)
    }

    /// Every random battle, or `None` if they haven't been recorded.
    ///
    /// # Errors
    ///
    /// If one can't be read, or was recorded on the wrong Showdown.
    ///
    /// # Panics
    ///
    /// If checking one does.
    pub fn random(&self) -> Result<Option<Vec<(String, Outcome)>>, String> {
        let folder = self.root.join(".cache/parity/random");
        // Written last, so an interrupted recording isn't used.
        if !folder.join("done").exists() {
            return Ok(None);
        }
        let mut paths = list(&folder)?;
        paths.retain(|path| path.extension().is_some_and(|e| e == "json"));
        paths.sort();
        let check = |path: &PathBuf| {
            let battle: Battle = read_json(path)?;
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let outcome = self.check(&battle.scenario, &battle.recording)?;
            Ok((name.into_owned(), outcome))
        };
        let threads = thread::available_parallelism().map_or(1, usize::from);
        let share = paths.len().div_ceil(threads).max(1);
        thread::scope(|scope| {
            let workers: Vec<_> = paths
                .chunks(share)
                .map(|paths| scope.spawn(move || paths.iter().map(check).collect::<Vec<_>>()))
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().expect("a check panicked"))
                .collect::<Result<Vec<_>, String>>()
                .map(Some)
        })
    }

    /// Checks a scenario against its recording.
    ///
    /// # Errors
    ///
    /// If it was recorded on a different Showdown than its patch uses.
    pub fn check(&self, scenario: &Scenario, recording: &Recording) -> Result<Outcome, String> {
        // A scenario the engine can't set up is for `check` to report.
        if let Ok(patch) = check::patch(scenario)
            && self.commits.get(&patch.to_string()) != Some(&recording.showdown)
        {
            return Err(format!(
                "recorded on a different Showdown than patch {patch} uses: run \
                 `cargo xtask parity record`"
            ));
        }
        Ok(check::check(scenario, recording))
    }
}

/// Every JSON file in a folder and the folders inside it, in order. A missing folder
/// has none.
///
/// # Errors
///
/// If a folder can't be read.
pub fn json_files(top: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut folders = vec![top.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if !folder.exists() {
            continue;
        }
        for path in list(&folder)? {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn list(folder: &Path) -> Result<Vec<PathBuf>, String> {
    fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
        .map_err(|e| format!("{}: {e}", folder.display()))
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads a JSON file.
///
/// # Errors
///
/// If it can't be read, or isn't what's expected.
pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    parse_json(path, &read(path)?)
}

fn parse_json<T: serde::de::DeserializeOwned>(path: &Path, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes a file, and the folders it's in if they're missing.
///
/// # Errors
///
/// If it can't be written.
pub fn write_file(path: &Path, text: &str) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, text))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn hash(text: &str) -> String {
    let digest = Sha256::digest(text);
    digest.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a string");
        hex
    })
}
