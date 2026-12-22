//! `parity/coverage-excluded.toml`: Showdown's code that no Champions battle can reach, or
//! that the maintainer left out for now, so it isn't counted. The file's opening comment has
//! its rules.
//!
//! `cargo xtask parity coverage` passes these to the harness as JSON, and the parity site's
//! data has them too, so a change to their form has to be one that `main`'s site can read.

use serde::{Deserialize, Serialize};

use crate::{Repo, read};

/// Code that isn't counted, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exclusion {
    /// Why no battle can reach it, or why it's left out although one can.
    pub reason: String,
    /// What would let a battle reach it, such as `item:powerherb`, if ps-data ever had it. A
    /// test in `xtask` checks that it doesn't, and the harness that Showdown knows the name.
    #[serde(default)]
    pub needs: Vec<String>,
    /// Whole effects.
    #[serde(default)]
    pub effects: Vec<String>,
    /// Single blocks of code.
    #[serde(default)]
    pub blocks: Vec<Block>,
}

/// One block of an effect's code, or a whole function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    /// The effect, or one of the battle engine's classes, such as `engine:pokemon`.
    pub effect: String,
    /// The function it's in.
    pub callback: String,
    /// Its code, perhaps cut short. `None` for the whole function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Reads the file.
///
/// # Errors
///
/// If it can't be read, or has something it shouldn't.
pub fn exclusions(repo: &Repo) -> Result<Vec<Exclusion>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        excluded: Vec<Exclusion>,
    }
    let path = repo.excluded();
    let File { excluded } =
        toml::from_str(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(excluded)
}
