//! Updates `parity/exercised.json`: which effects' code the scenarios run on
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
    /// What would let a battle reach it, such as `item:powerherb`, if ps-data ever had it.
    /// A test checks that it doesn't, and the harness that Showdown knows the name.
    #[serde(default)]
    needs: Vec<String>,
    /// Whole effects.
    #[serde(default)]
    effects: Vec<String>,
    #[serde(default)]
    blocks: Vec<Block>,
}

/// One block of an effect's code, or a whole function.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Block {
    effect: String,
    callback: String,
    /// Missing for a whole function.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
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

    fn id(name: &str) -> String {
        let letters = name.chars().filter(char::is_ascii_alphanumeric);
        letters.map(|c| c.to_ascii_lowercase()).collect()
    }

    /// The ids of everything in one of ps-data's folders.
    fn ids(folder: &str) -> impl Iterator<Item = String> {
        let files = fs::read_dir(game_data().unwrap().join(folder)).unwrap();
        files.map(|file| {
            let path = file.unwrap().path();
            path.file_stem().unwrap().to_str().unwrap().to_owned()
        })
    }

    /// Conditions of mechanics that Champions doesn't have, so nothing in ps-data could bring
    /// them into a battle.
    const NEED_NOTHING: [&str; 2] = ["condition:dynamax", "condition:healreplacement"];

    /// ps-data has no list of conditions, so the test below can't look for one.
    #[test]
    fn an_excluded_condition_says_what_it_needs() {
        for exclusion in exclusions().unwrap() {
            for effect in &exclusion.effects {
                assert!(
                    !effect.starts_with("condition:")
                        || !exclusion.needs.is_empty()
                        || NEED_NOTHING.contains(&effect.as_str()),
                    "{effect} needs something, but `needs` doesn't say what"
                );
            }
        }
    }

    /// Whether ps-data has something in any patch: an item, a Pokémon, an ability that one has
    /// or a move that one learns. If it gets one that an exclusion says is missing, a battle
    /// could reach the code, whether or not one has yet.
    #[test]
    fn ps_data_has_nothing_that_an_exclusion_says_is_missing() {
        let mut had = std::collections::BTreeSet::new();
        had.extend(ids("items").map(|item| format!("item:{item}")));
        had.extend(ids("pokedex").map(|species| format!("pokemon:{species}")));
        for species in versions("pokedex") {
            let abilities = species["abilities"].as_object().unwrap().values();
            had.extend(abilities.map(|a| format!("ability:{}", id(a.as_str().unwrap()))));
        }
        for learnset in versions("learnsets") {
            let moves = learnset["moves"].as_array().unwrap().iter();
            had.extend(moves.map(|m| format!("move:{}", m.as_str().unwrap())));
        }
        for known in [
            "item:leftovers",
            "pokemon:mimikyu",
            "ability:intimidate",
            "move:protect",
        ] {
            assert!(had.contains(known), "{known}");
        }
        for exclusion in exclusions().unwrap() {
            for need in &exclusion.needs {
                let kind = need.split_once(':').map(|(kind, _)| kind);
                assert!(
                    matches!(kind, Some("item" | "pokemon" | "ability" | "move")),
                    "{need} isn't something ps-data could have"
                );
            }
            for missing in exclusion.effects.iter().chain(&exclusion.needs) {
                assert!(!had.contains(missing), "ps-data has {missing}");
            }
        }
    }

    /// Some code is excluded because it only runs for a Pokémon of another species.
    #[test]
    fn no_other_pokemon_has_morpekos_or_palafins_ability() {
        for (ability, holder) in [("hungerswitch", "Morpeko"), ("zerotohero", "Palafin")] {
            for species in versions("pokedex") {
                let mut abilities = species["abilities"].as_object().unwrap().values();
                let name = species["name"].as_str().unwrap();
                if abilities.any(|a| id(a.as_str().unwrap()) == ability) {
                    assert!(name.starts_with(holder), "{name} has {ability}");
                }
            }
        }
    }
}
