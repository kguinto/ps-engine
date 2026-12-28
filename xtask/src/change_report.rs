//! How a build's functions differ from `parity/showdown-code.txt`, and where to see what changed,
//! for `cargo xtask parity showdown-changes` (`showdown_changes.rs`).
//!
//! A function is changed if its hash differs, new if the file doesn't have it, and gone if the
//! build doesn't. Each is named with the commit it was checked against. To show what changed,
//! this links to GitHub's diff between that commit and the build's, when both are known, and,
//! when the build of the checked commit is still in `.cache/showdown/`, lists its code again
//! and writes each changed or gone function before and after into
//! `.cache/parity/showdown-changes/`, for `git diff --no-index`. It does that only where the
//! old build's source still has the hash the file has, so the "before" is what was checked.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use parity_files::Versions;

use crate::code_hashes::{Checked, Key, hash};
use crate::{repo, showdown, showdown_changes};

/// How a build's functions differ from the file's.
pub struct Changes {
    /// Functions in both whose hash differs.
    pub changed: Vec<Key>,
    /// Functions in the build that the file doesn't have.
    pub new: Vec<Key>,
    /// Functions in the file that the build no longer has.
    pub gone: Vec<Key>,
}

impl Changes {
    /// How the hashes `now` differ from the file's lines, each list sorted by key.
    pub fn between(file: &BTreeMap<Key, Checked>, now: &BTreeMap<Key, String>) -> Self {
        let changed = now
            .iter()
            .filter(|(key, hash)| file.get(*key).is_some_and(|old| old.hash != **hash))
            .map(|(key, _)| key.clone())
            .collect();
        let new = now.keys().filter(|key| !file.contains_key(*key)).cloned();
        let gone = file.keys().filter(|key| !now.contains_key(*key)).cloned();
        Self {
            changed,
            new: new.collect(),
            gone: gone.collect(),
        }
    }

    /// How many functions changed, are new or are gone, in all.
    pub fn len(&self) -> usize {
        self.changed.len() + self.new.len() + self.gone.len()
    }

    /// Whether the build's functions are all as the file says.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The functions, under what happened to them, each with the commit it was checked against.
    pub fn report(&self, file: &BTreeMap<Key, Checked>) -> String {
        let mut text = String::new();
        for (heading, keys) in [
            ("changed", &self.changed),
            ("new", &self.new),
            ("gone", &self.gone),
        ] {
            if keys.is_empty() {
                continue;
            }
            let _ = writeln!(text, "{heading}:");
            for key @ (effect, name) in keys {
                match file.get(key) {
                    Some(Checked { commit, .. }) => {
                        let _ = writeln!(text, "  {effect} {name} (checked at {commit})");
                    }
                    None => {
                        let _ = writeln!(text, "  {effect} {name}");
                    }
                }
            }
        }
        text
    }
}

/// Points to what changed: GitHub's diff between the commits, and each changed function's
/// source before and after, where the build it was checked against is still here.
pub fn explain(
    changes: &Changes,
    file: &BTreeMap<Key, Checked>,
    sources: &BTreeMap<Key, String>,
    commit: Option<&str>,
    regulation: &str,
) -> Result<(), String> {
    let folder = repo().showdown_changes();
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let versions = Versions::read(&repo())?;
    let checked: BTreeSet<&str> = changes
        .changed
        .iter()
        .chain(&changes.gone)
        .filter_map(|key| file.get(key).map(|c| c.commit.as_str()))
        .collect();
    let mut written = 0;
    for short in checked {
        let full = versions
            .iter()
            .map(|(_, version)| version.commit.as_str())
            .find(|full| full.starts_with(short));
        match (full, commit) {
            (Some(full), Some(now)) => println!(
                "Showdown's changes: https://github.com/smogon/pokemon-showdown/compare/{full}...{now}"
            ),
            (None, _) => println!("{short} isn't a patch's commit, so its build can't be found"),
            (_, None) => println!(
                "the build's folder isn't named for its commit, so there's no link to GitHub's diff"
            ),
        }
        let Some(dir) = full.and_then(showdown::built_commit) else {
            continue;
        };
        // An older build may lack effects that ps-data has, which only means they're new since.
        let Ok((before, _)) = showdown_changes::list_skipping_absent(&dir, regulation) else {
            println!("couldn't list the code of {short}'s build, to compare");
            continue;
        };
        let keys = changes.changed.iter().chain(&changes.gone);
        for key in keys.filter(|key| file.get(*key).is_some_and(|c| c.commit == short)) {
            let Some(old) = before.get(key).filter(|old| hash(old) == file[key].hash) else {
                continue;
            };
            save(&folder.join("before"), key, old)?;
            save(
                &folder.join("after"),
                key,
                sources.get(key).map_or("", String::as_str),
            )?;
            written += 1;
        }
    }
    if written > 0 {
        println!(
            "{written} functions before and after: git diff --no-index {0}/before {0}/after",
            folder.display()
        );
    }
    Ok(())
}

/// Writes a function's source as `<kind>/<id>/<name>.js`, or `engine/<class>/<name>.js`.
pub fn save(folder: &Path, key @ (effect, name): &Key, source: &str) -> Result<(), String> {
    check_name(key)?;
    let path = folder
        .join(effect.replace(':', "/"))
        .join(format!("{name}.js"));
    let parent = path.parent().expect("it's in a folder");
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    fs::write(&path, format!("{source}\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// Fails if an effect's or function's name could lead its file out of the folder. The names are
/// Showdown's own, so this only guards against a surprise in the build.
pub fn check_name((effect, name): &Key) -> Result<(), String> {
    for part in [effect, name] {
        if part.contains(['/', '\\']) || part.contains("..") {
            return Err(format!(
                "{effect} {name:?}: {part:?} can't be a file's name, so its source isn't written"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_could_leave_the_folder_is_refused() {
        let key = |effect: &str, name: &str| (effect.to_owned(), name.to_owned());
        assert!(check_name(&key("item:leftovers", "onResidual")).is_ok());
        assert!(check_name(&key("engine:battle", "runEvent")).is_ok());
        for bad in [
            key("item:../x", "onResidual"),
            key("item:leftovers", "a/b"),
            key("item:leftovers", "a\\b"),
            key("item:leftovers", ".."),
        ] {
            let error = check_name(&bad).unwrap_err();
            assert!(error.contains(&format!("{:?}", bad.1)), "{error}");
        }
    }

    #[test]
    fn changed_new_and_gone_functions_are_told_apart() {
        let key = |name: &str| ("item:x".to_owned(), name.to_owned());
        let checked = |hash: &str| Checked {
            hash: hash.to_owned(),
            commit: "c".to_owned(),
        };
        let file = BTreeMap::from([
            (key("same"), checked("1")),
            (key("changed"), checked("2")),
            (key("gone"), checked("3")),
        ]);
        let now = BTreeMap::from([
            (key("same"), "1".to_owned()),
            (key("changed"), "9".to_owned()),
            (key("new"), "4".to_owned()),
        ]);
        let changes = Changes::between(&file, &now);
        assert_eq!(changes.changed, [key("changed")]);
        assert_eq!(changes.new, [key("new")]);
        assert_eq!(changes.gone, [key("gone")]);
        assert_eq!(
            changes.report(&file),
            "changed:\n  item:x changed (checked at c)\nnew:\n  item:x new\ngone:\n  item:x gone (checked at c)\n"
        );
    }
}
