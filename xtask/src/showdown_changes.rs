//! Tells when Showdown changes code that a Champions battle can reach, for
//! `cargo xtask parity showdown-changes`, so the engine's port of it can be checked again.
//!
//! The code is every function that coverage measures: each effect's own functions, and the
//! battle engine's methods and the regulation's rules. `parity/harness/src/function-sources.ts`
//! lists them with the same code as coverage, and gives their source, in a file under
//! `.cache/parity/`. What `parity/coverage-excluded.toml` leaves out as a whole, a whole effect
//! or a whole function, is dropped, unless its kind is `left-out`, which a battle can reach. A
//! function with only some blocks excluded is kept whole.
//!
//! Each function's source is hashed (`code_hashes.rs`), and the hashes compared with
//! `parity/showdown-code.txt`, against a build: the newest patch's, or any other folder, such as
//! a build of Showdown's latest commit for a daily run. The check fails on any function whose
//! hash differs, that's new, or that's gone, and `change_report.rs` names each and shows what
//! changed. Only `--write` writes the file: a line's commit stays as long as its hash does, so
//! it says when that code was last looked at, not when the file was.
//!
//! The effects are the pinned ps-data's, which has every patch's, so an older patch's build lacks
//! some. The check lists only the newest's, where a missing effect is an error; `--older`
//! (`older_patches.rs`) lists the older builds too, skipping what each lacks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{fs, process};

use parity_files::{Exclusion, ExclusionKind, exclusions};
use serde::Deserialize;

use crate::change_report::{Changes, explain};
use crate::code_hashes::{self, COMMIT_DIGITS, Checked, Key, hash};
use crate::{coverage, harness, repo, showdown};

/// What an effect or class starts with, such as `ability:` or `engine:`.
const KINDS: [&str; 5] = ["ability:", "item:", "move:", "condition:", "engine:"];

/// A function and its source, as the harness lists it.
#[derive(Deserialize)]
struct Listed {
    effect: String,
    name: String,
    source: String,
}

/// Compares the file with a build: the newest patch's, or the one in `folder`. Either way the
/// functions are listed for the newest patch's regulation, since a folder's build, such as
/// Showdown's latest commit, has no patch of its own.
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
    let file = code_hashes::read()?;
    let sources = list(&dir, &version.regulation)?;
    let now = hashes(&sources);
    let changes = Changes::between(&file, &now);
    if changes.is_empty() {
        println!(
            "{} functions of Showdown's, all as last checked",
            file.len()
        );
        return Ok(());
    }
    print!("{}", changes.report(&file));
    let explained = explain(
        &changes,
        &file,
        &sources,
        commit.as_deref(),
        &version.regulation,
    );
    Err(failure(changes.len(), explained))
}

/// The check's error when `changed` functions differ: their count, then the error that
/// explaining them gave, if any, such as on a name `check_name` refuses, so the count isn't lost.
fn failure(changed: usize, explained: Result<(), String>) -> String {
    let failed = explained
        .err()
        .map(|e| format!("\n{e}"))
        .unwrap_or_default();
    format!(
        "{changed} of Showdown's functions changed since they were checked: check the engine's \
         port of each, then run `cargo xtask parity showdown-changes --write`{failed}"
    )
}

/// Writes the file from the newest patch's build: every function, or only those of `effects`,
/// such as `ability:intimidate` or `engine:battle`.
pub fn write(effects: &[&str]) -> Result<(), String> {
    // Before listing the build, which takes a while, so a slip shows at once.
    if let Some(odd) = effects
        .iter()
        .find(|e| !KINDS.iter().any(|k| e.starts_with(k)))
    {
        return Err(format!(
            "{odd} isn't an effect or a class, such as ability:intimidate or engine:battle"
        ));
    }
    let before = code_hashes::read_or_empty()?;
    let (version, dir) = showdown::newest()?;
    let now = hashes(&list(&dir, &version.regulation)?);
    let commit = version.commit.get(..COMMIT_DIGITS).ok_or_else(|| {
        format!(
            "parity/versions.toml: the commit {:?} is shorter than {COMMIT_DIGITS} digits",
            version.commit
        )
    })?;
    let after = accept(&before, &now, effects, commit)?;
    code_hashes::write(&after)?;
    let changed = Changes::between(&before, &now).len();
    println!(
        "{} functions; {changed} were new, changed or gone before this",
        after.len()
    );
    Ok(())
}

/// The file's lines once the changes from `before` to `now` are accepted, for every function or
/// only those of `effects`, checked at `commit`. A function that wasn't chosen keeps its line, or
/// stays out if it's new, so the check still names it.
fn accept(
    before: &BTreeMap<Key, Checked>,
    now: &BTreeMap<Key, String>,
    effects: &[&str],
    commit: &str,
) -> Result<BTreeMap<Key, Checked>, String> {
    // An effect gone from the build is only in `before`, and naming it drops its lines.
    let known: BTreeSet<&str> = now
        .keys()
        .chain(before.keys())
        .map(|(effect, _)| effect.as_str())
        .collect();
    if let Some(unknown) = effects.iter().find(|effect| !known.contains(*effect)) {
        return Err(format!(
            "neither Showdown nor the file has code for {unknown}"
        ));
    }
    let chosen = |key: &Key| effects.is_empty() || effects.contains(&key.0.as_str());
    let mut after = BTreeMap::new();
    for (key, hash) in now {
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
    for (key, old) in before {
        if !now.contains_key(key) && !chosen(key) {
            after.insert(key.clone(), old.clone());
        }
    }
    Ok(after)
}

/// Every function of a build that a battle can reach, with its source, by its key. It fails if
/// the build lacks an effect that ps-data has.
pub fn list(dir: &Path, regulation: &str) -> Result<BTreeMap<Key, String>, String> {
    listing(dir, regulation, false).map(|(functions, _)| functions)
}

/// The same as `list`, for a build that may lack effects that ps-data has, such as an older
/// patch's: it skips them, and gives their ids too, such as `ability:specialorder`.
pub fn list_skipping_absent(
    dir: &Path,
    regulation: &str,
) -> Result<(BTreeMap<Key, String>, Vec<String>), String> {
    listing(dir, regulation, true)
}

/// Lists a build's functions with the harness's `function-sources.ts`, and drops those the
/// exclusions leave out as a whole. With `skip_absent`, the harness skips the effects of
/// ps-data that the build lacks and names them, as `list_skipping_absent` needs; without it,
/// as for `list`, the harness fails on one, and the names it gives are always empty.
fn listing(
    dir: &Path,
    regulation: &str,
    skip_absent: bool,
) -> Result<(BTreeMap<Key, String>, Vec<String>), String> {
    // In the repo's own cache rather than the shared temporary folder, where the name could be
    // guessed. They're named for this process, so that runs at the same time each have their own.
    let file = |name: &str| {
        repo()
            .showdown_changes()
            .with_file_name(format!("{name}-{}.json", process::id()))
    };
    let (output, absent) = (file("function-sources"), file("absent-effects"));
    let parent = output.parent().expect("it's in a folder");
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let path = |path: &Path| path.display().to_string();
    let data = path(&coverage::game_data()?);
    let (dir, output_arg, absent_arg) = (path(dir), path(&output), path(&absent));
    let mut args = vec![dir.as_str(), &data, regulation, &output_arg];
    if skip_absent {
        args.push(&absent_arg);
    }
    let read =
        |file: &Path| fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    let listed = harness::node("function-sources", &args).and_then(|()| {
        let absent = if skip_absent {
            read(&absent)?
        } else {
            "[]".to_owned()
        };
        Ok((read(&output)?, absent))
    });
    // They're only for this run, so failing to delete them doesn't matter.
    let _ = fs::remove_file(&output);
    let _ = fs::remove_file(&absent);
    let (listed, absent) = listed?;
    let listed: Vec<Listed> =
        serde_json::from_str(&listed).map_err(|e| format!("function-sources.ts: {e}"))?;
    let absent: Vec<String> =
        serde_json::from_str(&absent).map_err(|e| format!("function-sources.ts: {e}"))?;
    Ok((reachable(listed, &exclusions(&repo())?)?, absent))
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

    fn key(effect: &str, name: &str) -> Key {
        (effect.to_owned(), name.to_owned())
    }

    fn checked(hash: &str, commit: &str) -> Checked {
        Checked {
            hash: hash.to_owned(),
            commit: commit.to_owned(),
        }
    }

    #[test]
    fn writing_accepts_every_change_or_only_the_effects_named() {
        let before = BTreeMap::from([
            (key("item:a", "same"), checked("1", "old")),
            (key("item:a", "changed"), checked("2", "old")),
            (key("item:b", "changed"), checked("3", "old")),
            (key("item:b", "gone"), checked("4", "old")),
        ]);
        let now = BTreeMap::from([
            (key("item:a", "same"), "1".to_owned()),
            (key("item:a", "changed"), "9".to_owned()),
            (key("item:b", "changed"), "8".to_owned()),
            (key("item:b", "new"), "7".to_owned()),
        ]);
        let all = accept(&before, &now, &[], "new").unwrap();
        assert_eq!(
            all,
            BTreeMap::from([
                (key("item:a", "same"), checked("1", "old")),
                (key("item:a", "changed"), checked("9", "new")),
                (key("item:b", "changed"), checked("8", "new")),
                (key("item:b", "new"), checked("7", "new")),
            ])
        );
        let only_a = accept(&before, &now, &["item:a"], "new").unwrap();
        assert_eq!(
            only_a,
            BTreeMap::from([
                (key("item:a", "same"), checked("1", "old")),
                (key("item:a", "changed"), checked("9", "new")),
                (key("item:b", "changed"), checked("3", "old")),
                (key("item:b", "gone"), checked("4", "old")),
            ])
        );
        assert!(accept(&before, &now, &["item:c"], "new").is_err());
    }

    /// Explaining can fail once the count is known, and the count has to come first.
    #[test]
    fn a_refused_name_still_gives_the_count_then_the_error() {
        let refused = crate::change_report::check_name(&key("item:../x", "onStart"));
        let error = refused.clone().unwrap_err();
        let message = failure(3, refused);
        assert!(
            message.starts_with("3 of Showdown's functions changed"),
            "{message}"
        );
        assert!(
            message.ends_with(&format!("--write`\n{error}")),
            "{message}"
        );
        assert!(failure(3, Ok(())).ends_with("--write`"));
    }

    /// When Showdown deletes an effect, it's only in the file, and naming it has to clear it.
    #[test]
    fn an_effect_gone_from_the_build_can_be_named_to_drop_it() {
        let before = BTreeMap::from([
            (key("item:kept", "onStart"), checked("1", "old")),
            (key("item:deleted", "onStart"), checked("2", "old")),
        ]);
        let now = BTreeMap::from([(key("item:kept", "onStart"), "1".to_owned())]);
        let after = accept(&before, &now, &["item:deleted"], "new").unwrap();
        assert_eq!(
            after,
            BTreeMap::from([(key("item:kept", "onStart"), checked("1", "old"))])
        );
    }
}
