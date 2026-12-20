//! Installs the repo's Git hooks, which are in `.githooks/`.
//!
//! Git doesn't install hooks from a repo by itself, so each clone runs
//! `cargo xtask hooks install` once. It points Git's `core.hooksPath` at
//! `.githooks/`, which then applies to every worktree of that clone. Nothing
//! depends on the hooks: CI runs the same checks itself.

use std::process::Command;

use crate::root;

/// Has Git use the hooks in `.githooks/`.
pub fn install() -> Result<(), String> {
    let status = Command::new("git")
        .args(["config", "core.hooksPath", ".githooks"])
        .current_dir(root())
        .status()
        .map_err(|e| format!("couldn't run git: {e}"))?;
    if !status.success() {
        return Err("git config failed".to_owned());
    }
    println!("Git now runs the hooks in .githooks/");
    Ok(())
}
