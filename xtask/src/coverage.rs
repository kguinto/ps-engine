//! Updates `exercised.json`: which effects' code the scenarios run on Showdown, for
//! `cargo xtask parity coverage`. It also updates `verified.json`, the same from only the
//! scenarios that `status.json` says match, and the engine's list of effects that have code,
//! `crates/ps-engine/effects-with-code.txt`. The first three are in `.cache/parity/status/`,
//! which Git ignores (`Repo::status_folder`); the list is kept in the repo.
//!
//! `parity/harness/src/coverage.ts` does the measuring. This finds what it needs: the
//! Showdown builds, the random battles in `.cache/`, and the copy of ps-data that Cargo
//! downloaded, so that the effects listed are those of the commit the engine is pinned to.
//! It also passes on `parity/coverage-excluded.toml`, which Node can't read, as JSON in a
//! temporary file: as an argument, it would be longer than Linux lets one be (128 KiB). The
//! file is named for this process, so that runs at the same time each have their own.

use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::{env, fs};

use parity_files::exclusions;
use serde::Deserialize;

use crate::{harness, repo, root, showdown};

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

/// Measures every scenario and random battle, which have to be recorded first.
pub fn write() -> Result<(), String> {
    let repo = repo();
    if !repo.random_battles_are_recorded() {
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
    let file = env::temp_dir().join(format!("ps-engine-exclusions-{}.json", process::id()));
    let json = serde_json::to_string(&exclusions(&repo)?).map_err(|e| e.to_string())?;
    fs::write(&file, json).map_err(|e| format!("{}: {e}", file.display()))?;
    let exclusions = path(&file);
    let effect_list = path(&root().join("crates/ps-engine/effects-with-code.txt"));
    let status = repo.status_folder();
    fs::create_dir_all(&status).map_err(|e| format!("{}: {e}", status.display()))?;
    let args = [
        &versions,
        &data,
        &parity,
        &path(&repo.random_battles()),
        &exclusions,
        &effect_list,
        &path(&status),
    ];
    let measured = harness::node("coverage", &args.map(String::as_str));
    // It's only for this run, so failing to delete it doesn't matter.
    let _ = fs::remove_file(&file);
    measured
}

/// The `data` folder of the ps-data commit that `Cargo.toml` pins.
pub(crate) fn game_data() -> Result<PathBuf, String> {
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
    use std::fs;

    use parity_files::ExclusionKind;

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
        for exclusion in exclusions(&repo()).unwrap() {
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
    /// could reach the code, whether or not one has yet. An entry left out for now is passed
    /// over: a battle can reach it, so ps-data may well have it, as an older patch has Pound.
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
        for exclusion in exclusions(&repo()).unwrap() {
            for need in &exclusion.needs {
                let kind = need.split_once(':').map(|(kind, _)| kind);
                assert!(
                    matches!(kind, Some("item" | "pokemon" | "ability" | "move")),
                    "{need} isn't something ps-data could have"
                );
            }
            if exclusion.kind == ExclusionKind::LeftOut {
                continue;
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
