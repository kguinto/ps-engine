//! Where everything about parity is kept, from the top of the repo.

use std::fs;
use std::path::{Path, PathBuf};

/// The repo, or a folder laid out like it for a test.
#[derive(Clone, Debug)]
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// The repo at `root`.
    #[must_use]
    pub fn at(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    /// The folder of scenarios.
    #[must_use]
    pub fn scenarios(&self) -> PathBuf {
        self.root.join("parity/scenarios")
    }

    /// A scenario's file, by its name, such as `turn/leftovers-fastest-first`.
    #[must_use]
    pub fn scenario(&self, name: &str) -> PathBuf {
        self.scenarios().join(format!("{name}.json"))
    }

    /// A scenario's name, from its file.
    #[must_use]
    pub fn scenario_name(&self, file: &Path) -> String {
        let name = file.strip_prefix(self.scenarios()).unwrap_or(file);
        name.with_extension("").display().to_string()
    }

    /// The folder of recordings, each with the same path in it as its scenario.
    #[must_use]
    pub fn recordings(&self) -> PathBuf {
        self.root.join("parity/recordings")
    }

    /// The recording of a scenario, by the scenario's name.
    #[must_use]
    pub fn recording(&self, name: &str) -> PathBuf {
        self.recordings().join(format!("{name}.json"))
    }

    /// The folder of random battles.
    #[must_use]
    pub fn random_battles(&self) -> PathBuf {
        self.root.join(".cache/parity/random")
    }

    /// A random battle's file, by its number, such as `0279`.
    #[must_use]
    pub fn random_battle(&self, number: &str) -> PathBuf {
        self.random_battles().join(format!("{number}.json"))
    }

    /// Whether every random battle has been recorded. Recording that was interrupted leaves
    /// some behind, which aren't to be used.
    #[must_use]
    pub fn random_battles_are_recorded(&self) -> bool {
        self.random_marker().exists()
    }

    /// Notes that every random battle has been recorded.
    ///
    /// # Errors
    ///
    /// If that can't be written.
    pub fn mark_random_battles_recorded(&self) -> Result<(), String> {
        let marker = self.random_marker();
        fs::write(&marker, "").map_err(|e| format!("{}: {e}", marker.display()))
    }

    fn random_marker(&self) -> PathBuf {
        self.random_battles().join("done")
    }

    /// The folder for `cargo xtask parity explore`: new random battles, numbered past
    /// the fixed ones, in `battles/`, and its report of how they differ from Showdown.
    /// Each run starts it afresh.
    #[must_use]
    pub fn explored(&self) -> PathBuf {
        self.root.join(".cache/parity/explore")
    }

    /// The folder of new random battles that `cargo xtask parity explore` played.
    #[must_use]
    pub fn explored_battles(&self) -> PathBuf {
        self.explored().join("battles")
    }

    /// The folder where `cargo xtask parity make-legal` works: a rewrite of each scenario, or why
    /// it has none, and its report. Each run starts it afresh.
    #[must_use]
    pub fn legal_teams(&self) -> PathBuf {
        self.root.join(".cache/parity/legal-teams")
    }

    /// The folder where the viewer's traces, views and pages go.
    #[must_use]
    pub fn views(&self) -> PathBuf {
        self.root.join(".cache/parity/views")
    }

    /// The folder of the files that say how parity stands: [`Repo::status`],
    /// [`Repo::status_page`], [`Repo::exercised`] and [`Repo::verified`]. They're made from
    /// everything else, so they aren't kept in the repo: CI makes them for each commit, and
    /// keeps them as an artifact.
    #[must_use]
    pub fn status_folder(&self) -> PathBuf {
        self.root.join(".cache/parity/status")
    }

    /// Each scenario's verdict, and a summary of the random battles.
    #[must_use]
    pub fn status(&self) -> PathBuf {
        self.status_folder().join("status.json")
    }

    /// The page that shows [`Repo::status`].
    #[must_use]
    pub fn status_page(&self) -> PathBuf {
        self.status_folder().join("status.md")
    }

    /// Which of Showdown's code the scenarios run.
    #[must_use]
    pub fn exercised(&self) -> PathBuf {
        self.status_folder().join("exercised.json")
    }

    /// Which of Showdown's code the scenarios that the engine matches run.
    #[must_use]
    pub fn verified(&self) -> PathBuf {
        self.status_folder().join("verified.json")
    }

    /// Showdown's code that isn't counted.
    pub(crate) fn excluded(&self) -> PathBuf {
        self.root.join("parity/coverage-excluded.toml")
    }

    /// The Showdown version for each patch.
    pub(crate) fn versions(&self) -> PathBuf {
        self.root.join("parity/versions.toml")
    }

    /// Each function of Showdown's that a Champions battle can reach, with a hash of its
    /// source and the commit it was last checked against. Written by
    /// `cargo xtask parity showdown-changes --write`.
    #[must_use]
    pub fn showdown_code(&self) -> PathBuf {
        self.root.join("parity/showdown-code.txt")
    }

    /// Where `cargo xtask parity showdown-changes` puts the source of each function that
    /// changed, before and after, to compare.
    #[must_use]
    pub fn showdown_changes(&self) -> PathBuf {
        self.root.join(".cache/parity/showdown-changes")
    }

    /// Where `cargo xtask parity showdown-changes --older` puts the source of each function that
    /// differs between an older patch's build and the newest's, a folder for each older patch.
    #[must_use]
    pub fn older_patch_changes(&self) -> PathBuf {
        self.root.join(".cache/parity/older-patch-changes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scenario_is_named_by_its_path() {
        let repo = Repo::at(Path::new("/repo"));
        let file = repo.scenario("turn/leftovers");
        assert_eq!(
            file,
            Path::new("/repo/parity/scenarios/turn/leftovers.json")
        );
        assert_eq!(repo.scenario_name(&file), "turn/leftovers");
    }
}
