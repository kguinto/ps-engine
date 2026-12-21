//! Updates `parity/exercised.json`: which effects' code the recorded battles run on
//! Showdown, for `cargo xtask parity coverage`.
//!
//! `parity/harness/src/coverage.ts` does the measuring. This finds what it needs: the
//! Showdown builds, the random battles in `.cache/`, and the copy of ps-data that Cargo
//! downloaded, so that the effects listed are those of the commit the engine is pinned to.
//! It also passes on `parity/coverage-excluded.toml`, which Node can't read.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::{harness, root, showdown};

/// The parts used of what `cargo metadata` prints.
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
}

/// What's in `parity/coverage-excluded.toml`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exclusions {
    excluded: Vec<Exclusion>,
}

/// Code that doesn't count, and why.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Exclusion {
    reason: String,
    /// Whole effects.
    #[serde(default)]
    effects: Vec<String>,
    #[serde(default)]
    blocks: Vec<Block>,
}

/// One block of an effect's code.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Block {
    effect: String,
    callback: String,
    code: String,
}

/// Measures every scenario and random battle, which have to be recorded first.
pub fn write() -> Result<(), String> {
    let random = root().join(".cache/parity/random");
    // Written once all of them are recorded.
    if !random.join("done").exists() {
        return Err(
            "the random battles aren't recorded: run `cargo xtask parity record`".to_owned(),
        );
    }
    let versions = showdown::versions_json()?;
    // Otherwise the newest build there is would be an older patch's.
    if !showdown::newest_is_built()? {
        return Err("the newest Showdown isn't built: run `cargo xtask showdown fetch`".to_owned());
    }
    let path = |path: &Path| path.display().to_string();
    let (data, parity) = (path(&game_data()?), path(&root().join("parity")));
    let exclusions = serde_json::to_string(&exclusions()?).map_err(|e| e.to_string())?;
    let args = [&versions, &data, &parity, &path(&random), &exclusions];
    harness::node("coverage", &args.map(String::as_str))
}

fn exclusions() -> Result<Vec<Exclusion>, String> {
    let path = root().join("parity/coverage-excluded.toml");
    let error = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let text = fs::read_to_string(&path).map_err(|e| error(&e))?;
    let exclusions: Exclusions = toml::from_str(&text).map_err(|e| error(&e))?;
    Ok(exclusions.excluded)
}

/// The `data` folder of the ps-data commit that `Cargo.toml` pins.
fn game_data() -> Result<PathBuf, String> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version=1", "--locked"])
        .current_dir(root())
        .output()
        .map_err(|e| format!("couldn't run cargo: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let metadata: Metadata =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let manifest = metadata
        .packages
        .into_iter()
        .find(|package| package.name == "ps-data")
        .ok_or("the workspace doesn't use ps-data")?
        .manifest_path;
    // The crate is in packages/rust, and the data it's built from is at the top.
    let data = manifest
        .ancestors()
        .nth(3)
        .ok_or("ps-data isn't where it's expected")?
        .join("data");
    if data.join("abilities").is_dir() {
        Ok(data)
    } else {
        Err(format!("{} has no game data", data.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_game_data_is_found() {
        let data = game_data().unwrap();
        assert!(data.join("moves/perishsong.json").exists());
    }

    /// Every version of everything in one of ps-data's folders.
    fn versions(folder: &str) -> Vec<serde_json::Value> {
        let files = fs::read_dir(game_data().unwrap().join(folder)).unwrap();
        files
            .flat_map(|file| {
                let text = fs::read_to_string(file.unwrap().path()).unwrap();
                let entry: serde_json::Value = serde_json::from_str(&text).unwrap();
                entry["versions"].as_array().unwrap().clone()
            })
            .collect()
    }

    /// Whether a Pokémon has or learns something, in any patch. If ps-data gives one an
    /// excluded ability or move, a battle could reach it, whether or not one has yet.
    #[test]
    fn no_pokemon_has_an_excluded_ability_or_move() {
        let id = |name: &str| -> String {
            let letters = name.chars().filter(char::is_ascii_alphanumeric);
            letters.map(|c| c.to_ascii_lowercase()).collect()
        };
        let mut had = std::collections::BTreeSet::new();
        for species in versions("pokedex") {
            let abilities = species["abilities"].as_object().unwrap().values();
            had.extend(abilities.map(|a| format!("ability:{}", id(a.as_str().unwrap()))));
        }
        for learnset in versions("learnsets") {
            let moves = learnset["moves"].as_array().unwrap().iter();
            had.extend(moves.map(|m| format!("move:{}", m.as_str().unwrap())));
        }
        assert!(had.contains("ability:intimidate") && had.contains("move:protect"));
        for effect in exclusions().unwrap().iter().flat_map(|e| &e.effects) {
            assert!(!had.contains(effect), "a Pokémon has {effect}");
        }
    }
}
