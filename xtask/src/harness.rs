//! Runs the harness: the TypeScript in `parity/harness/` that drives Showdown.

use std::process::Command;

use crate::{root, showdown};

/// Records random battles and plays each one again, to check the harness itself.
pub fn check(count: &str) -> Result<(), String> {
    let count: u32 = count
        .parse()
        .map_err(|_| format!("not a number of battles: {count:?}"))?;
    for (regulation, dir) in showdown::built()? {
        println!("{regulation}, on Showdown {}", showdown::short(&dir));
        let dir = dir.display().to_string();
        node("check", &[&dir, &regulation, &count.to_string()])?;
    }
    Ok(())
}

/// Runs one of the harness's scripts, showing its output.
fn node(script: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new("node")
        .arg(root().join(format!("parity/harness/src/{script}.ts")))
        .args(args)
        .status()
        .map_err(|e| format!("couldn't run node: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{script}.ts failed"))
    }
}
