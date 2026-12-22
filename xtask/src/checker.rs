//! Runs the `parity` crate's program, built with the `parity` profile: natively, or as
//! WebAssembly.
//!
//! Natively, it's `cargo run`, in the root of the repo, so a relative path is relative to
//! that. As WebAssembly, it's built for `wasm32-wasip1` and run with
//! [Wasmtime](https://wasmtime.dev), which has to be installed, as does that target
//! (`rustup target add wasm32-wasip1`). The engine has no WASI code of its own: WASI only
//! gives the checker its files and output, so this runs the same engine code a browser
//! would, with a 32-bit `usize`.
//!
//! A WebAssembly program only sees the folders it's given. It's given the repo at the same
//! path, since the checker finds the repo by the path it was built in. A `.cache` that's a
//! link to another folder, as in a worktree, is given at its own path too, since Wasmtime
//! won't follow a link out of a folder. So is each folder a command names, such as where a
//! file goes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::root;

/// Where the program runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// On this machine.
    Natively,
    /// As WebAssembly.
    AsWasm,
}

impl Runs {
    /// Takes `--wasm` out of a command's arguments, to say where it runs.
    pub fn from_args<'a>(args: &[&'a str]) -> (Self, Vec<&'a str>) {
        let rest: Vec<&str> = args.iter().copied().filter(|a| *a != "--wasm").collect();
        let runs = if rest.len() < args.len() {
            Self::AsWasm
        } else {
            Self::Natively
        };
        (runs, rest)
    }
}

/// The target the WebAssembly program is built for.
const WASM_TARGET: &str = "wasm32-wasip1";

/// Runs the program natively.
pub fn run(args: &[&str]) -> Result<(), ()> {
    run_on(Runs::Natively, args, &[])
}

/// Runs the program. As WebAssembly, it's given `folders` as well as the repo: they're
/// made if they don't exist, and a relative one is relative to the repo.
pub fn run_on(runs: Runs, args: &[&str], folders: &[&str]) -> Result<(), ()> {
    let mut command = match runs {
        Runs::Natively => {
            let mut command = Command::new("cargo");
            command.args(["run", "--quiet", "--locked"]).args([
                "--profile=parity",
                "--package=parity",
                "--",
            ]);
            command
        }
        Runs::AsWasm => {
            build_wasm()?;
            let mut command = Command::new("wasmtime");
            command.arg("run");
            for (host, guest) in wasm_folders(folders)? {
                command.arg(format!("--dir={}::{}", host.display(), guest.display()));
            }
            command.arg(wasm_target_dir().join("parity/parity.wasm"));
            command
        }
    };
    let status = command
        .args(args)
        .current_dir(root())
        .status()
        .map_err(|e| eprintln!("couldn't run {}: {e}", command.get_program().display()))?;
    if status.success() { Ok(()) } else { Err(()) }
}

fn build_wasm() -> Result<(), ()> {
    let status = Command::new("cargo")
        .args(["build", "--quiet", "--locked"])
        .args(["--profile=parity", "--package=parity"])
        .arg(format!("--target={WASM_TARGET}"))
        .current_dir(root())
        .status()
        .map_err(|e| eprintln!("couldn't run cargo: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        eprintln!("if the target is missing, run `rustup target add {WASM_TARGET}`");
        Err(())
    }
}

fn wasm_target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root().join("target"), PathBuf::from)
        .join(WASM_TARGET)
}

/// The folders to give a WebAssembly program, each as where it is and where the program
/// sees it.
fn wasm_folders(named: &[&str]) -> Result<Vec<(PathBuf, PathBuf)>, ()> {
    let root = root();
    let mut folders = vec![(root.clone(), root.clone())];
    let cache = root.join(".cache");
    if cache.is_symlink() {
        let target = fs::canonicalize(&cache).map_err(|e| eprintln!("{}: {e}", cache.display()))?;
        folders.push((target, cache));
    }
    for folder in named {
        let folder = root.join(folder);
        fs::create_dir_all(&folder).map_err(|e| eprintln!("{}: {e}", folder.display()))?;
        if !folder.starts_with(&root) {
            folders.push((folder.clone(), folder));
        }
    }
    Ok(folders)
}

/// The folder a file is in. A file named without one is in the repo's root.
pub fn folder_of(file: &str) -> String {
    Path::new(file)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map_or_else(|| ".".to_owned(), |parent| parent.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_is_taken_from_the_arguments() {
        assert_eq!(
            Runs::from_args(&["--write", "--wasm"]),
            (Runs::AsWasm, vec!["--write"])
        );
        assert_eq!(
            Runs::from_args(&["--write"]),
            (Runs::Natively, vec!["--write"])
        );
    }

    #[test]
    fn a_file_is_in_a_folder() {
        assert_eq!(folder_of("/tmp/a/prints.txt"), "/tmp/a");
        assert_eq!(folder_of("prints.txt"), ".");
    }
}
