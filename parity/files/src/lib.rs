//! What `cargo xtask` and the `parity` crate both have to know about parity's files: where
//! they're kept ([`Repo`]), and how to read the two that are written by hand,
//! `parity/versions.toml` ([`Versions`]) and `parity/coverage-excluded.toml`
//! ([`exclusions()`]).
//!
//! It's a crate of its own so that each is described once. It can't depend on `ps-engine`:
//! `xtask` uses it, and shouldn't have to wait for the engine to compile. The harness has its
//! own type for exclusions, in `parity/harness/src/exclusions.ts`, since it's TypeScript.

mod exclusions;
mod repo;
mod versions;

pub use exclusions::{Answer, Block, ExcludedOutcome, Exclusion, ExclusionKind, exclusions};
pub use repo::Repo;
pub use versions::{Version, Versions};

use std::fs;
use std::path::Path;

/// Reads a file as text. An error names the file.
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
