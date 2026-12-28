//! Tells when Showdown changes code that a Champions battle can reach, for
//! `cargo xtask parity showdown-changes`, so the engine's port of it can be checked again.
//!
//! The code is every function that coverage measures: each effect's own functions, and the
//! battle engine's methods and the regulation's rules. `parity/harness/src/function-sources.ts`
//! lists them with the same code as coverage, and gives their source. What
//! `parity/coverage-excluded.toml` leaves out as a whole, a whole effect or a whole function, is
//! dropped, unless its kind is `left-out`, which a battle can reach. A function with only some
//! blocks excluded is kept whole.
//!
//! Each function's source is normalized, every run of whitespace made one space, and hashed with
//! SHA-256, of which the first 16 hex digits are kept. That's plenty to see a change, and keeps
//! `parity/showdown-code.txt` small. The file has a line for each function, sorted, with its hash
//! and the commit it was last checked against. Only `--write` writes it: a line's commit stays
//! as long as its hash does, so it says when that code was last looked at, not when the file was.
//!
//! The check compares the file with a build: the newest patch's, or any other folder, such as a
//! build of Showdown's latest commit for a daily run. It fails on any function whose hash
//! differs, that's new, or that's gone, and names each. When the build of the commit a changed
//! function was checked against is in `.cache/showdown/`, it also writes both versions of each
//! one into `.cache/parity/showdown-changes/`, to compare with `git diff --no-index`, and it
//! always gives a link to the two commits' diff on GitHub when both are known.
//!
//! Older patches can't be compared yet: the harness finds effects from the pinned ps-data, and an
//! older build lacks some of them, so listing its code fails (#67).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, process};

use parity_files::{Exclusion, ExclusionKind, Versions, exclusions};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{coverage, harness, repo, showdown};

/// How many hex digits of a commit a line keeps.
const COMMIT_DIGITS: usize = 12;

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
# changes hashes without changing what the code does. That's a false alarm: check the port
# again and rewrite the file.
";

/// A function and its source, as the harness lists it.
#[derive(Deserialize)]
struct Listed {
    effect: String,
    name: String,
    source: String,
}

/// A function: its effect or class, and its name in it.
type Key = (String, String);

/// A line of the file: a function's hash, and the commit it was checked against.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Checked {
    hash: String,
    commit: String,
}

/// Compares the file with a build: the newest patch's, or the one in `folder`.
pub fn check(folder: Option<&str>) -> Result<(), String> {
    let (version, newest) = showdown::newest()?;
    let (dir, commit) = match folder {
        None => (newest, Some(version.commit.clone())),
        Some(folder) => {
            let dir = PathBuf::from(folder);
            if !dir.join("dist/sim").is_dir() {
                return Err(format!("{folder} isn't a build of Showdown"));
            }
            let commit = git_commit(&dir);
            (dir, commit)
        }
    };
    let sources = list(&dir, &version.regulation)?;
    let now = hashes(&sources);
    let file = read_file()?;
    let changes = Changes::between(&file, &now);
    if changes.is_empty() {
        println!(
            "{} functions of Showdown's, all as last checked",
            file.len()
        );
        return Ok(());
    }
    print!("{}", changes.report(&file));
    explain(
        &changes,
        &file,
        &sources,
        commit.as_deref(),
        &version.regulation,
    )?;
    Err(format!(
        "{} of Showdown's functions changed since they were checked: check the engine's port \
         of each, then run `cargo xtask parity showdown-changes --write`",
        changes.len()
    ))
}

/// Writes the file from the newest patch's build: every function, or only those of `effects`,
/// such as `ability:intimidate` or `engine:battle`.
pub fn write(effects: &[&str]) -> Result<(), String> {
    let (version, dir) = showdown::newest()?;
    let now = hashes(&list(&dir, &version.regulation)?);
    let path = repo().showdown_code();
    let before = if path.exists() {
        read_file()?
    } else {
        BTreeMap::new()
    };
    let commit = &version.commit[..COMMIT_DIGITS];
    let chosen = |key: &Key| effects.is_empty() || effects.contains(&key.0.as_str());
    let mut after = BTreeMap::new();
    for (key, hash) in &now {
        let line = match before.get(key) {
            Some(old) if old.hash == *hash => old.clone(),
            Some(old) if !chosen(key) => old.clone(),
            None if !chosen(key) => continue,
            _ => Checked {
                hash: hash.clone(),
                commit: commit.to_owned(),
            },
        };
        after.insert(key.clone(), line);
    }
    // A function that's gone stays until it's chosen, so the check still names it.
    for (key, old) in &before {
        if !now.contains_key(key) && !chosen(key) {
            after.insert(key.clone(), old.clone());
        }
    }
    let known: BTreeSet<&str> = now.keys().map(|(effect, _)| effect.as_str()).collect();
    if let Some(unknown) = effects.iter().find(|effect| !known.contains(*effect)) {
        return Err(format!("Showdown has no code for {unknown}"));
    }
    fs::write(&path, file_text(&after)).map_err(|e| format!("{}: {e}", path.display()))?;
    let changed = Changes::between(&before, &now).len();
    println!(
        "{} functions; {changed} were new, changed or gone before this",
        after.len()
    );
    Ok(())
}

/// The file, with a line for each function.
fn file_text(lines: &BTreeMap<Key, Checked>) -> String {
    let mut text = HEADER.to_owned();
    for ((effect, name), Checked { hash, commit }) in lines {
        // Writing to a `String` can't fail.
        let _ = writeln!(text, "{effect} {name} {hash} {commit}");
    }
    text
}

/// Every function of a build that a battle can reach, with its source, by its key.
fn list(dir: &Path, regulation: &str) -> Result<BTreeMap<Key, String>, String> {
    let output =
        std::env::temp_dir().join(format!("ps-engine-function-sources-{}.json", process::id()));
    let path = |path: &Path| path.display().to_string();
    let data = path(&coverage::game_data()?);
    let listed = harness::node(
        "function-sources",
        &[&path(dir), &data, regulation, &path(&output)],
    )
    .and_then(|()| fs::read_to_string(&output).map_err(|e| format!("{}: {e}", output.display())));
    // It's only for this run, so failing to delete it doesn't matter.
    let _ = fs::remove_file(&output);
    let listed: Vec<Listed> =
        serde_json::from_str(&listed?).map_err(|e| format!("function-sources.ts: {e}"))?;
    reachable(listed, &exclusions(&repo())?)
}

/// The functions that the exclusions don't leave out as a whole, by their key.
fn reachable(
    listed: Vec<Listed>,
    exclusions: &[Exclusion],
) -> Result<BTreeMap<Key, String>, String> {
    let counted = exclusions
        .iter()
        .filter(|e| e.kind != ExclusionKind::LeftOut);
    let mut effects = BTreeSet::new();
    let mut functions = BTreeSet::new();
    for exclusion in counted {
        effects.extend(exclusion.effects.iter().map(String::as_str));
        let whole = exclusion.blocks.iter().filter(|block| block.code.is_none());
        functions.extend(whole.map(|block| (block.effect.as_str(), block.callback.as_str())));
    }
    let mut found = BTreeMap::new();
    for Listed {
        effect,
        name,
        source,
    } in listed
    {
        if effects.contains(effect.as_str()) || functions.contains(&(&*effect, &*name)) {
            continue;
        }
        // The file separates its fields with spaces.
        if effect.contains(char::is_whitespace) || name.contains(char::is_whitespace) {
            return Err(format!("{effect} {name:?} has a space in its name"));
        }
        if found.insert((effect, name), source).is_some() {
            return Err("the harness listed a function twice".to_owned());
        }
    }
    Ok(found)
}

/// Each function's hash.
fn hashes(sources: &BTreeMap<Key, String>) -> BTreeMap<Key, String> {
    sources
        .iter()
        .map(|(key, source)| (key.clone(), hash(source)))
        .collect()
}

/// The hash of a function's source, with its whitespace normalized.
fn hash(source: &str) -> String {
    let normalized = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let digest = Sha256::digest(normalized.as_bytes());
    let mut hex = String::new();
    for byte in &digest[..HASH_DIGITS / 2] {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

fn read_file() -> Result<BTreeMap<Key, Checked>, String> {
    let path = repo().showdown_code();
    let text = fs::read_to_string(&path).map_err(|e| {
        format!(
            "{}: {e}; run `cargo xtask parity showdown-changes --write`",
            path.display()
        )
    })?;
    parse(&text).map_err(|e| format!("{}: {e}", path.display()))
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

/// How a build's functions differ from the file's.
struct Changes {
    changed: Vec<Key>,
    new: Vec<Key>,
    gone: Vec<Key>,
}

impl Changes {
    fn between(file: &BTreeMap<Key, Checked>, now: &BTreeMap<Key, String>) -> Self {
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

    fn len(&self) -> usize {
        self.changed.len() + self.new.len() + self.gone.len()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The functions, under what happened to them, each with the commit it was checked against.
    fn report(&self, file: &BTreeMap<Key, Checked>) -> String {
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
fn explain(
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
        // An older build may lack effects that ps-data has, and then can't be listed.
        let Ok(before) = list(&dir, regulation) else {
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
fn save(folder: &Path, (effect, name): &Key, source: &str) -> Result<(), String> {
    let path = folder
        .join(effect.replace(':', "/"))
        .join(format!("{name}.js"));
    let parent = path.parent().expect("it's in a folder");
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    fs::write(&path, format!("{source}\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// The commit a build was made from, if its folder is named for one, as `.cache/showdown/`'s
/// are.
fn git_commit(dir: &Path) -> Option<String> {
    let name = dir.canonicalize().ok()?.file_name()?.to_str()?.to_owned();
    (name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit())).then_some(name)
}

#[cfg(test)]
mod tests {
    use parity_files::Block;

    use super::*;

    fn listed(effect: &str, name: &str) -> Listed {
        Listed {
            effect: effect.to_owned(),
            name: name.to_owned(),
            source: format!("{name}() {{ return 1; }}"),
        }
    }

    fn exclusion(
        kind: ExclusionKind,
        effects: &[&str],
        blocks: &[(&str, &str, bool)],
    ) -> Exclusion {
        Exclusion {
            kind,
            reason: String::new(),
            needs: Vec::new(),
            effects: effects.iter().map(|&e| e.to_owned()).collect(),
            blocks: blocks
                .iter()
                .map(|&(effect, callback, whole)| Block {
                    effect: effect.to_owned(),
                    callback: callback.to_owned(),
                    code: (!whole).then(|| "return 1;".to_owned()),
                })
                .collect(),
            outcomes: Vec::new(),
        }
    }

    #[test]
    fn only_whitespace_is_normalized() {
        assert_eq!(hash("f() {\n  return 1;\n}"), hash("f() { return 1; }"));
        assert_ne!(hash("f() { return 1; }"), hash("f() { return 2; }"));
        assert_eq!(hash("x").len(), HASH_DIGITS);
    }

    #[test]
    fn what_is_excluded_as_a_whole_is_left_out_unless_a_battle_can_reach_it() {
        let found = reachable(
            vec![
                listed("ability:airlock", "onStart"),
                listed("item:leftovers", "onResidual"),
                listed("engine:battle", "maybeTriggerEndlessBattleClause"),
                listed("engine:battle", "runEvent"),
                listed("engine:pokemon", "getItem"),
            ],
            &[
                exclusion(ExclusionKind::NotInChampions, &["ability:airlock"], &[]),
                exclusion(
                    ExclusionKind::LeftOut,
                    &[],
                    &[("engine:battle", "maybeTriggerEndlessBattleClause", true)],
                ),
                exclusion(
                    ExclusionKind::CantHappen,
                    &[],
                    &[
                        ("engine:battle", "runEvent", false),
                        ("engine:pokemon", "getItem", true),
                    ],
                ),
            ],
        )
        .unwrap();
        let keys: Vec<_> = found.keys().map(|(e, n)| format!("{e} {n}")).collect();
        assert_eq!(
            keys,
            [
                "engine:battle maybeTriggerEndlessBattleClause",
                "engine:battle runEvent",
                "item:leftovers onResidual",
            ]
        );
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

    /// The committed file has to be as `--write` makes it, sorted and with its header, so a
    /// hand edit shows.
    #[test]
    fn the_committed_file_is_as_written() {
        let text = fs::read_to_string(repo().showdown_code()).unwrap();
        assert!(text.starts_with(HEADER));
        let file = parse(&text).unwrap();
        for Checked { hash, commit } in file.values() {
            assert_eq!(hash.len(), HASH_DIGITS);
            assert_eq!(commit.len(), COMMIT_DIGITS);
        }
        assert_eq!(text, file_text(&file));
    }
}
