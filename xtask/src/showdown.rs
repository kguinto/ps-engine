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
//! battles use. The `parity-files` crate reads it.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use parity_files::{Version, Versions};

use crate::{repo, root};

const REPOSITORY: &str = "https://github.com/smogon/pokemon-showdown.git";

/// Written once a build has finished, so that one that was interrupted isn't used.
const DONE: &str = ".built-by-xtask";

/// The oldest Node, as major and minor version, that the harness supports. Keep it
/// in step with `engines` in `parity/harness/package.json`.
const OLDEST_NODE: (u32, u32) = (26, 0);

/// Downloads and builds Showdown for each patch, unless that's been done already.
pub fn fetch(patches: &[&str]) -> Result<(), String> {
    let versions = Versions::read(&repo())?;
    let wanted = match patches {
        [] => vec![versions.commit(None)?],
        ["all"] => versions.iter().map(|(_, v)| v.commit.as_str()).collect(),
        patches => patches
            .iter()
            .map(|patch| versions.commit(Some(patch)))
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
    let versions = Versions::read(&repo())?;
    let dir = directory(versions.commit(patch)?);
    if !dir.join(DONE).exists() {
        return Err("not built yet: run `cargo xtask showdown fetch`".to_owned());
    }
    println!("{}", dir.display());
    Ok(())
}

/// Whether the newest patch's version has been built.
pub fn newest_is_built() -> Result<bool, String> {
    let versions = Versions::read(&repo())?;
    Ok(directory(versions.commit(None)?).join(DONE).exists())
}

/// The patches whose version hasn't been built.
pub fn not_built() -> Result<Vec<String>, String> {
    Ok(Versions::read(&repo())?
        .iter()
        .filter(|(_, version)| !directory(&version.commit).join(DONE).exists())
        .map(|(patch, _)| patch.to_owned())
        .collect())
}

/// Every version that's been built, with the newest regulation played in its patch.
pub fn built() -> Result<Vec<(String, PathBuf)>, String> {
    let built: Vec<_> = Versions::read(&repo())?
        .iter()
        .map(|(_, version)| (version.regulation.clone(), directory(&version.commit)))
        .filter(|(_, dir)| dir.join(DONE).exists())
        .collect();
    if built.is_empty() {
        return Err("nothing is built yet: run `cargo xtask showdown fetch`".to_owned());
    }
    Ok(built)
}

/// Every version that's been built, oldest first, as JSON for the harness.
pub fn versions_json() -> Result<String, String> {
    let versions: Vec<_> = Versions::read(&repo())?
        .iter()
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

/// The newest patch's version: its commit, its regulation and where it's built, if it is.
pub fn newest() -> Result<(Version, PathBuf), String> {
    let versions = Versions::read(&repo())?;
    let (_, version) = versions
        .iter()
        .last()
        .ok_or("versions.toml lists no patch")?;
    let dir = directory(&version.commit);
    if !dir.join(DONE).exists() {
        return Err("the newest Showdown isn't built: run `cargo xtask showdown fetch`".to_owned());
    }
    Ok((version.clone(), dir))
}

/// The finished build of a commit, if there is one, whether or not a patch lists it.
pub fn built_commit(commit: &str) -> Option<PathBuf> {
    let dir = directory(commit);
    dir.join(DONE).exists().then_some(dir)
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
    fn old_versions_of_node_are_refused() {
        for version in ["v26.0.0", "v26.15.0", "v27.0.0"] {
            assert_eq!(check_node_version(version), Ok(()));
        }
        for version in ["v25.9.0", "v24.12.0", "v9.99.0", "", "node"] {
            assert!(check_node_version(version).is_err(), "{version}");
        }
    }
}
