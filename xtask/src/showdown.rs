//! Downloads and builds the versions of Pokémon Showdown listed in
//! `parity/versions.toml`, for `cargo xtask showdown`.
//!
//! Each commit is fetched from GitHub on its own. Its dependencies are installed
//! from its lockfile with install scripts turned off, and it's built in
//! `.cache/showdown/<commit>/`. A marker file is written once a build finishes,
//! so one that was interrupted is started again, and a lock beside each build
//! makes a second run wait rather than build in the same place. Node 26 or
//! newer is checked for first.
//!
//! The list also gives the newest regulation played in each patch, which random
//! battles use.

use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::root;

const REPOSITORY: &str = "https://github.com/smogon/pokemon-showdown.git";

/// Written once a build has finished, so that one that was interrupted isn't used.
const DONE: &str = ".built-by-xtask";

/// The oldest Node, as major and minor version, that the harness supports. Keep it
/// in step with `engines` in `parity/harness/package.json`.
const OLDEST_NODE: (u32, u32) = (26, 0);

/// The version of Showdown that a game patch is checked against.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    commit: String,
    /// The newest regulation played in the patch.
    regulation: String,
}

/// The version for each game patch, oldest patch first.
struct Commits(Vec<(String, Version)>);

impl Commits {
    fn read() -> Result<Self, String> {
        let path = root().join("parity/versions.toml");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self, String> {
        let commits: BTreeMap<String, Version> =
            toml::from_str(text).map_err(|e| format!("versions.toml: {e}"))?;
        let mut commits: Vec<_> = commits.into_iter().collect();
        for (patch, Version { commit, .. }) in &commits {
            if date(patch).is_none() {
                return Err(format!("versions.toml: {patch:?} isn't a patch id"));
            }
            // It becomes part of a path and of a command, so be strict.
            if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "versions.toml: {commit:?} isn't a full commit hash"
                ));
            }
        }
        // As text, 2026.12.2 would come before 2026.4.11.
        commits.sort_by_key(|(patch, _)| date(patch));
        Ok(Self(commits))
    }

    /// The commit for a patch, or for the newest one.
    fn get(&self, patch: Option<&str>) -> Result<&str, String> {
        let found = match patch {
            None => self.0.last(),
            Some(patch) => self.0.iter().find(|(id, _)| id == patch),
        };
        found
            .map(|(_, version)| version.commit.as_str())
            .ok_or_else(|| {
                let known: Vec<_> = self.0.iter().map(|(id, _)| id.as_str()).collect();
                format!(
                    "no Showdown commit for patch {}; there are {}",
                    patch.unwrap_or("(newest)"),
                    known.join(", ")
                )
            })
    }
}

/// A patch id's year, month and day.
fn date(patch: &str) -> Option<[u16; 3]> {
    let parts: Vec<u16> = patch
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// Downloads and builds Showdown for each patch, unless that's been done already.
pub fn fetch(patches: &[&str]) -> Result<(), String> {
    let commits = Commits::read()?;
    let wanted = match patches {
        [] => vec![commits.get(None)?],
        ["all"] => commits.0.iter().map(|(_, v)| v.commit.as_str()).collect(),
        patches => patches
            .iter()
            .map(|patch| commits.get(Some(patch)))
            .collect::<Result<_, _>>()?,
    };
    for commit in wanted {
        let dir = build(commit)?;
        println!("{}", dir.display());
    }
    Ok(())
}

/// Prints where a patch's build is.
pub fn print_path(patch: Option<&str>) -> Result<(), String> {
    let commits = Commits::read()?;
    let dir = directory(commits.get(patch)?);
    if !dir.join(DONE).exists() {
        return Err("not built yet: run `cargo xtask showdown fetch`".to_owned());
    }
    println!("{}", dir.display());
    Ok(())
}

/// Whether the newest patch's version has been built.
pub fn newest_is_built() -> Result<bool, String> {
    let commits = Commits::read()?;
    Ok(directory(commits.get(None)?).join(DONE).exists())
}

/// The patches whose version hasn't been built.
pub fn not_built() -> Result<Vec<String>, String> {
    Ok(Commits::read()?
        .0
        .into_iter()
        .filter(|(_, version)| !directory(&version.commit).join(DONE).exists())
        .map(|(patch, _)| patch)
        .collect())
}

/// Every version that's been built, with the newest regulation played in its patch.
pub fn built() -> Result<Vec<(String, PathBuf)>, String> {
    let built: Vec<_> = Commits::read()?
        .0
        .into_iter()
        .map(|(_, version)| (version.regulation, directory(&version.commit)))
        .filter(|(_, dir)| dir.join(DONE).exists())
        .collect();
    if built.is_empty() {
        return Err("nothing is built yet: run `cargo xtask showdown fetch`".to_owned());
    }
    Ok(built)
}

/// Every version that's been built, oldest first, as JSON for the harness.
pub fn versions_json() -> Result<String, String> {
    let versions: Vec<_> = Commits::read()?
        .0
        .into_iter()
        .map(|(patch, version)| (directory(&version.commit), patch, version))
        .filter(|(dir, ..)| dir.join(DONE).exists())
        .map(|(dir, patch, Version { commit, regulation })| {
            serde_json::json!({
                "patch": patch, "commit": commit, "regulation": regulation, "dir": dir,
            })
        })
        .collect();
    if versions.is_empty() {
        return Err("nothing is built yet: run `cargo xtask showdown fetch`".to_owned());
    }
    Ok(serde_json::Value::from(versions).to_string())
}

/// The start of a build's commit, for showing.
pub fn short(dir: &Path) -> String {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    name.chars().take(7).collect()
}

fn directory(commit: &str) -> PathBuf {
    root().join(".cache/showdown").join(commit)
}

fn build(commit: &str) -> Result<PathBuf, String> {
    let dir = directory(commit);
    if dir.join(DONE).exists() {
        return Ok(dir);
    }
    check_node()?;

    // Held until this returns, so that two runs can't build in the same directory.
    let _lock = lock(&dir.with_extension("lock"))?;
    if dir.join(DONE).exists() {
        // Another run built it while this one waited.
        return Ok(dir);
    }
    if dir.exists() {
        // Left over from a build that didn't finish.
        fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;

    eprintln!("downloading Showdown {}", &commit[..7]);
    run(&dir, "git", &["init", "--quiet"])?;
    let fetch = ["fetch", "--quiet", "--depth=1", REPOSITORY, commit];
    run(&dir, "git", &fetch)?;
    run(
        &dir,
        "git",
        &["checkout", "--quiet", "--detach", "FETCH_HEAD"],
    )?;

    eprintln!("installing its dependencies");
    // Only what its lockfile lists, and without running any of their scripts.
    let install = ["ci", "--ignore-scripts", "--no-audit", "--no-fund"];
    run(&dir, "npm", &install)?;

    eprintln!("building it");
    run(&dir, "node", &["build"])?;
    fs::write(dir.join(DONE), "").map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Locks a file, waiting if another run has it. The system unlocks it when the run
/// ends, even if it was interrupted.
fn lock(path: &Path) -> Result<File, String> {
    let error = |e| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(error)?;
    }
    let file = File::create(path).map_err(error)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            eprintln!("waiting for another run to finish building");
            file.lock().map_err(error)?;
        }
        Err(TryLockError::Error(e)) => return Err(error(e)),
    }
    Ok(file)
}

/// Checks that Node is new enough to build Showdown.
fn check_node() -> Result<(), String> {
    let output = Command::new("node")
        .arg("--version")
        .output()
        .map_err(|e| format!("couldn't run node: {e}"))?;
    check_node_version(String::from_utf8_lossy(&output.stdout).trim())
}

/// Checks a version as Node prints it, such as `v26.0.0`.
fn check_node_version(version: &str) -> Result<(), String> {
    let (major, minor) = OLDEST_NODE;
    let mut parts = version.trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u32>().ok();
    match next().zip(next()) {
        Some(found) if found >= OLDEST_NODE => Ok(()),
        Some(_) => Err(format!(
            "building Showdown needs Node {major}.{minor} or newer, but this is {version}"
        )),
        None => Err(format!("couldn't read Node's version from {version:?}")),
    }
}

/// Runs a program, showing what it printed only if it fails.
fn run(dir: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("couldn't run {program}: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "`{program} {}` failed in {}\n{}{}",
        args.join(" "),
        dir.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_patch_is_listed_with_its_newest_regulation() {
        let patches: Vec<_> = ps_data::data()
            .patches
            .iter()
            .map(|p| {
                (
                    p.id.to_string(),
                    p.regulations.iter().max().unwrap().clone(),
                )
            })
            .collect();
        let listed: Vec<_> = Commits::read()
            .unwrap()
            .0
            .into_iter()
            .map(|(patch, version)| (patch, version.regulation))
            .collect();
        assert_eq!(listed, patches);
    }

    #[test]
    fn the_newest_patch_uses_the_commit_ps_data_was_made_from() {
        let commits = Commits::read().unwrap();
        assert_eq!(commits.get(None), Ok(&*ps_data::data().manifest.commit));
    }

    #[test]
    fn only_full_hashes_are_accepted() {
        let parse = |patch: &str, commit: &str| {
            Commits::parse(&format!(
                "[\"{patch}\"]\ncommit = \"{commit}\"\nregulation = \"M-A\""
            ))
        };
        let hash = "24c80eefdadc02bbcac1d3a3e69c9f89dad244f7";
        assert!(parse("2026.4.11", hash).is_ok());
        assert!(parse("april", hash).is_err());
        for commit in ["24c80ee", "../../../../../../../../../../../../tmp/x", ""] {
            assert!(parse("2026.4.11", commit).is_err());
        }
    }

    #[test]
    fn old_versions_of_node_are_refused() {
        for version in ["v26.0.0", "v26.15.0", "v27.0.0"] {
            assert_eq!(check_node_version(version), Ok(()));
        }
        for version in ["v25.9.0", "v24.12.0", "v9.99.0", "", "node"] {
            assert!(check_node_version(version).is_err(), "{version}");
        }
    }
}
