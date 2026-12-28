//! What the repo holds for the checker: scenarios, their recordings, the random battles
//! in `.cache/`, and the Showdown commit for each patch.
//!
//! A scenario only counts as loaded if its recording is up to date: made from the
//! scenario as it is now, on the Showdown its patch uses. Otherwise it's an error
//! saying to record it again.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use parity_files::{Repo, Versions};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::check::{self, Outcome};
use crate::disk::{json_files, list, parse_json, read, read_json};
use crate::engine_events::EngineEvent;
use crate::recording::{Recording, Scenario};
use crate::threads;

/// Finds and loads battles, given where the repo is.
pub struct BattleFiles {
    /// Where everything is.
    pub repo: Repo,
    /// The Showdown commit for each patch.
    versions: Versions,
}

/// A random battle, as the harness saves it.
#[derive(Deserialize)]
struct Battle {
    scenario: Scenario,
    recording: Recording,
}

impl BattleFiles {
    /// Finds the repo this was built in, and reads which Showdown each patch uses.
    ///
    /// # Errors
    ///
    /// If `parity/versions.toml` can't be read.
    pub fn find() -> Result<Self, String> {
        // Without `..`, so that WebAssembly, which only sees the folders it's given, can
        // find the cache when it's a link to another folder.
        let checker = Path::new(env!("CARGO_MANIFEST_DIR"));
        Self::at(checker.ancestors().nth(2).unwrap_or(checker))
    }

    /// The battles in the repo at `root`, which tests make in a temporary folder.
    ///
    /// # Errors
    ///
    /// If its `parity/versions.toml` can't be read.
    pub fn at(root: &Path) -> Result<Self, String> {
        let repo = Repo::at(root);
        let versions = Versions::read(&repo)?;
        Ok(Self { repo, versions })
    }

    /// Every scenario in the repo, in order.
    ///
    /// # Errors
    ///
    /// If the folder can't be read.
    pub fn scenarios(&self) -> Result<Vec<PathBuf>, String> {
        json_files(&self.repo.scenarios())
    }

    /// Recordings whose scenario is gone, by the scenario's name.
    ///
    /// # Errors
    ///
    /// If the folder can't be read.
    pub fn orphans(&self) -> Result<Vec<String>, String> {
        let recordings = self.repo.recordings();
        let scenarios = self.repo.scenarios();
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
        self.repo.scenario_name(path)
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
        let file = self.repo.recording(&self.name(path));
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
            let path = self.repo.random_battle(number);
            if !path.exists() {
                return Err(format!(
                    "there's no random battle {number}: run `cargo xtask parity record`"
                ));
            }
            return read_battle(&path);
        }
        let path = self.repo.scenario(name);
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
        let Some(paths) = self.random_files()? else {
            return Ok(None);
        };
        let check = |path: &PathBuf| {
            let (scenario, recording) = read_battle(path)?;
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let outcome = self.check(&scenario, &recording)?;
            Ok((name.into_owned(), outcome))
        };
        threads::each(&paths, check)
            .into_iter()
            .collect::<Result<Vec<_>, String>>()
            .map(Some)
    }

    /// The files of every random battle, in order, or `None` if they haven't been
    /// recorded.
    ///
    /// # Errors
    ///
    /// If their folder can't be read.
    pub fn random_files(&self) -> Result<Option<Vec<PathBuf>>, String> {
        if !self.repo.random_battles_are_recorded() {
            return Ok(None);
        }
        let mut paths = list(&self.repo.random_battles())?;
        paths.retain(|path| path.extension().is_some_and(|e| e == "json"));
        paths.sort();
        Ok(Some(paths))
    }

    /// Checks a scenario against its recording.
    ///
    /// # Errors
    ///
    /// If it was recorded on a different Showdown than its patch uses.
    pub fn check(&self, scenario: &Scenario, recording: &Recording) -> Result<Outcome, String> {
        self.same_showdown(scenario, recording)?;
        Ok(check::check(scenario, recording))
    }

    /// Checks a scenario as [`BattleFiles::check`] does, with the engine's trace of each
    /// step it played.
    ///
    /// # Errors
    ///
    /// As [`BattleFiles::check`].
    pub fn check_traced(
        &self,
        scenario: &Scenario,
        recording: &Recording,
    ) -> Result<(Outcome, Vec<Vec<EngineEvent>>), String> {
        self.same_showdown(scenario, recording)?;
        Ok(check::check_traced(scenario, recording))
    }

    fn same_showdown(&self, scenario: &Scenario, recording: &Recording) -> Result<(), String> {
        // A scenario the engine can't set up is for `check` to report.
        if let Ok(patch) = check::patch(scenario)
            && self.versions.commit(Some(&patch.to_string())) != Ok(&recording.showdown)
        {
            return Err(format!(
                "recorded on a different Showdown than patch {patch} uses: run \
                 `cargo xtask parity record`"
            ));
        }
        Ok(())
    }
}

/// A random battle's file, as the harness saves it: the scenario it made up, and its
/// recording. New random battles, from `cargo xtask parity explore`, are saved the same way.
///
/// # Errors
///
/// If it can't be read.
pub fn read_battle(path: &Path) -> Result<(Scenario, Recording), String> {
    let battle: Battle = read_json(path)?;
    Ok((battle.scenario, battle.recording))
}

fn hash(text: &str) -> String {
    hex(&Sha256::digest(text))
}

/// Bytes, such as a hash, in hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a string");
        hex
    })
}
