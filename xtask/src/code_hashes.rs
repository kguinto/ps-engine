//! `parity/showdown-code.txt`: each function of Showdown's that a Champions battle can reach,
//! with a hash of its source and the commit it was last checked against. How a line is written
//! and read, and how a function's source is hashed, for `cargo xtask parity showdown-changes`
//! (`showdown_changes.rs`), which is the only thing that writes it.
//!
//! A line is `<effect or class> <function> <hash> <commit>`, sorted, after the header. The hash
//! is the first 16 hex digits of SHA-256 of the source with every run of whitespace made one
//! space, which is plenty to see a change and keeps the file small. Runs inside a string literal
//! are collapsed too, since telling them apart would mean parsing JavaScript. So a change to only
//! the spacing in a string goes unseen, which is harmless for telling when code changed: a
//! string that reaches the log is still checked against the recordings.
//!
//! The commit is the first 12 digits; the full one is found from `parity/versions.toml`, since
//! only a patch's build is ever written from.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

use sha2::{Digest, Sha256};

use crate::repo;

/// How many hex digits of a commit a line keeps.
pub const COMMIT_DIGITS: usize = 12;

/// How many hex digits of the hash a line keeps.
const HASH_DIGITS: usize = 16;

const HEADER: &str = "\
# Each function of Showdown's that a Champions battle can reach, with a hash of its source and
# the Showdown commit it was last checked against. Written by
# `cargo xtask parity showdown-changes --write`; don't edit it by hand.
#
# A line is: the effect or battle engine class, the function, the hash, and the first 12 digits
# of the commit. The functions are those coverage measures (parity/harness/src/effects.ts and
# engine-code.ts), less what parity/coverage-excluded.toml leaves out as a whole, unless it's
# `left-out`. The hash is the first 16 hex digits of the SHA-256 of the function's source in the
# build (`Function.prototype.toString`), with every run of whitespace made one space.
#
# It's checked against the newest patch's build only. Older patches' commits are pinned and
# never change, so there's nothing new to find in them; what matters is whether the code the
# engine was ported from has moved on. A line's commit only changes when its hash does and
# `--write` accepts it, so it says which version of that code the port was last checked
# against. For a part not ported yet, it's the commit it was listed from.
#
# A change to how Showdown builds its JavaScript, such as a new transpiler or minifier, also
# changes hashes without changing what the code does. So does a change to a comment: the source
# is what the build's JavaScript has, which keeps some of Showdown's comments. That's a false
# alarm: check the port again and rewrite the file.
";

/// A function: its effect or class, and its name in it.
pub type Key = (String, String);

/// A line of the file: a function's hash, and the commit it was checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The hash of the function's source, as [`hash`] gives it.
    pub hash: String,
    /// The first [`COMMIT_DIGITS`] digits of the Showdown commit it was last checked against.
    pub commit: String,
}

/// The hash of a function's source, with its whitespace normalized.
pub fn hash(source: &str) -> String {
    let normalized = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let digest = Sha256::digest(normalized.as_bytes());
    let mut hex = String::new();
    for byte in &digest[..HASH_DIGITS / 2] {
        // Writing to a `String` can't fail.
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Reads the file, or gives nothing if there isn't one yet.
pub fn read_or_empty() -> Result<BTreeMap<Key, Checked>, String> {
    if repo().showdown_code().exists() {
        read()
    } else {
        Ok(BTreeMap::new())
    }
}

/// Reads the file.
pub fn read() -> Result<BTreeMap<Key, Checked>, String> {
    let path = repo().showdown_code();
    let text = fs::read_to_string(&path).map_err(|e| {
        format!(
            "{}: {e}; run `cargo xtask parity showdown-changes --write`",
            path.display()
        )
    })?;
    parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes the file.
pub fn write(lines: &BTreeMap<Key, Checked>) -> Result<(), String> {
    let path = repo().showdown_code();
    fs::write(&path, text(lines)).map_err(|e| format!("{}: {e}", path.display()))
}

/// The file, with a line for each function.
fn text(lines: &BTreeMap<Key, Checked>) -> String {
    let mut text = HEADER.to_owned();
    for ((effect, name), Checked { hash, commit }) in lines {
        let _ = writeln!(text, "{effect} {name} {hash} {commit}");
    }
    text
}

fn parse(text: &str) -> Result<BTreeMap<Key, Checked>, String> {
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    lines
        .map(|line| match line.split(' ').collect::<Vec<_>>()[..] {
            [effect, name, hash, commit] => Ok((
                (effect.to_owned(), name.to_owned()),
                Checked {
                    hash: hash.to_owned(),
                    commit: commit.to_owned(),
                },
            )),
            _ => Err(format!("not a line it writes: {line:?}")),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whitespace_is_normalized() {
        assert_eq!(hash("f() {\n  return 1;\n}"), hash("f() { return 1; }"));
        assert_ne!(hash("f() { return 1; }"), hash("f() { return 2; }"));
        assert_eq!(hash("x").len(), HASH_DIGITS);
    }

    #[test]
    fn the_file_reads_back_as_written() {
        let text = format!("{HEADER}item:leftovers onResidual 0123456789abcdef 24c80eefdadc\n");
        let file = parse(&text).unwrap();
        let key = ("item:leftovers".to_owned(), "onResidual".to_owned());
        assert_eq!(file[&key].hash, "0123456789abcdef");
        assert_eq!(file[&key].commit, "24c80eefdadc");
        assert!(parse("item:leftovers onResidual\n").is_err());
    }

    /// The committed file has to be as `--write` makes it, sorted and with its header, so a
    /// hand edit shows.
    #[test]
    fn the_committed_file_is_as_written() {
        let written = fs::read_to_string(repo().showdown_code()).unwrap();
        assert!(written.starts_with(HEADER));
        let file = parse(&written).unwrap();
        for Checked { hash, commit } in file.values() {
            assert_eq!(hash.len(), HASH_DIGITS);
            assert_eq!(commit.len(), COMMIT_DIGITS);
        }
        assert_eq!(written, text(&file));
    }
}
