//! Reads the views a site is made from, and what the scenarios test, without trusting
//! them.
//!
//! The folder comes from a CI run, and a pull request's CI runs the pull request's code.
//! So it can hold anything, while this runs with `main`'s code:
//!
//! - A file's name becomes a path and part of an address, so only plain names are
//!   allowed ([`is_plain_name`]), and the view inside has to have the same name.
//! - Anything other than a folder or a JSON file, such as a link, is refused.
//! - There are limits on how many files and effects there are, and how big a file is
//!   ([`Limits`], [`MOST_EFFECTS`]), so that a mistake is explained, rather than using up the
//!   workflow's time or memory.
//! - Errors are quoted, since a line GitHub reads as a command could be hidden in one.
//!
//! `coverage.json` at the top holds what the scenarios test. Every other file is a view.
//!
//! One bad view refuses the whole folder. What the views say isn't checked, so whatever
//! uses them has to treat it as text.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::coverage::Coverage;
use crate::disk::read_json;
use crate::pages::effect_file;
use crate::view::View;

/// How much a folder can hold.
#[derive(Clone, Copy)]
struct Limits {
    /// Files and folders. Cloudflare allows 20,000 files on a site.
    entries: usize,
    /// The bytes in one file.
    file: u64,
    /// The bytes in all of them.
    total: u64,
}

/// Far more than there is. In December 2026, all 42 scenarios took 1 MB, and the random
/// battle with the biggest recording took 0.8 MB.
const LIMITS: Limits = Limits {
    entries: 10_000,
    file: 10 << 20,
    total: 250 << 20,
};

/// The most effects `coverage.json` can have, since each gets a page. There are 651 in
/// December 2026.
const MOST_EFFECTS: usize = 5_000;

/// Views by name.
pub(super) type Views = BTreeMap<String, View>;

/// The file with what the scenarios test, without `.json`. No view can have this name.
const COVERAGE: &str = "coverage";

/// What a folder holds.
#[derive(Default)]
pub(super) struct Data {
    pub(super) views: Views,
    /// Older runs of CI didn't write it. If it can't be read, this says why, and the views
    /// are still used: a pull request can change what it holds.
    pub(super) coverage: Option<Result<Coverage, String>>,
}

/// Whether a view's name can be used as a path and in an address: folders and a name,
/// each made of small letters, digits and hyphens. So there's no `..`, nothing starts at
/// the top of the disk, and nothing is a file Cloudflare treats specially, such as
/// `_worker.js`. The site's own pages take some names: `effects` is a folder of them.
fn is_plain_name(name: &str) -> bool {
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    name.len() <= 200
        && name.split('/').all(plain)
        && name.split('/').next_back() != Some("index")
        && !matches!(
            name.split('/').next(),
            Some("battles" | "effects" | "search" | "status")
        )
}

/// Reads everything in a folder. All of them have to be right.
pub(super) fn load(folder: &Path) -> Result<Data, String> {
    load_within(LIMITS, folder)
}

fn load_within(mut left: Limits, folder: &Path) -> Result<Data, String> {
    let mut data = Data::default();
    load_folder(folder, "", &mut left, &mut data)?;
    if data.views.is_empty() {
        return Err("there are no views".to_owned());
    }
    Ok(data)
}

/// Reads the views in a folder and those inside it. `prefix` is where it is in the top
/// one, such as `attack/`, and `left` is how much more there can be.
fn load_folder(
    folder: &Path,
    prefix: &str,
    left: &mut Limits,
    data: &mut Data,
) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{prefix:?}: {e}");
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        left.entries = left
            .entries
            .checked_sub(1)
            .ok_or("there are too many files")?;
        // This is what the entry itself is, so a link is neither a file nor a folder.
        let kind = entry.file_type().map_err(failed)?;
        let file = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let name = if kind.is_file() {
            file.strip_suffix(".json")
        } else {
            kind.is_dir().then_some(file.as_str())
        };
        let Some(name) = name.filter(|name| is_plain_name(name)) else {
            return Err(format!("{file:?} isn't a view with a plain name"));
        };
        if kind.is_dir() {
            load_folder(&entry.path(), &format!("{name}/"), left, data)?;
            continue;
        }
        // Checked before reading it, so that a huge one isn't read.
        let size = entry.metadata().map_err(failed)?.len();
        if size > left.file {
            return Err(format!("{name} is too big: {size} bytes"));
        }
        left.total = left
            .total
            .checked_sub(size)
            .ok_or("the views are too big, taken together")?;
        if name == COVERAGE {
            data.coverage = Some(
                read_json(&entry.path())
                    .map_err(|e| format!("{e:?}"))
                    .and_then(usable_effects),
            );
            continue;
        }
        let view: View = read_json(&entry.path()).map_err(|e| format!("{e:?}"))?;
        if view.name != name {
            return Err(format!("{name} holds a view named {:?}", view.name));
        }
        data.views.insert(name.to_owned(), view);
    }
    Ok(())
}

/// Refuses too many effects, or ones whose names can't be paths, since each gets a page.
fn usable_effects(coverage: Coverage) -> Result<Coverage, String> {
    let count = coverage.exercised.effects.len();
    if count > MOST_EFFECTS {
        return Err(format!("there are too many effects: {count}"));
    }
    match coverage
        .exercised
        .effects
        .keys()
        .find(|effect| effect_file(effect).is_none())
    {
        Some(effect) => Err(format!("{effect:?} isn't an effect with a plain name")),
        None => Ok(coverage),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Folder;
    use super::*;
    use crate::battle_files::BattleFiles;
    use crate::coverage::tests::coverage;
    use crate::exercised::Effect;

    #[test]
    fn only_plain_names_are_used() {
        for name in ["attack/life-orb", "random/0279", "example", "a/b/c"] {
            assert!(is_plain_name(name), "{name}");
        }
        let long = "a".repeat(201);
        for name in [
            "",
            "/etc/passwd",
            "../up",
            "attack/../../up",
            "attack//x",
            "attack/",
            "attack/.hidden",
            "attack/life orb",
            "attack/<b>",
            "attack\\x",
            "Attack/x",
            "-x",
            "_worker.js",
            "index",
            "attack/index",
            "battles",
            "battles/x",
            "search",
            "status",
            "effects/item-leftovers",
            "attack/x\n::error::",
            "javascript:x",
            &long,
        ] {
            assert!(!is_plain_name(name), "{name}");
        }
    }

    #[test]
    fn every_scenario_in_the_repo_has_a_plain_name() {
        let files = BattleFiles::find().unwrap();
        let scenarios = files.scenarios().unwrap();
        assert!(!scenarios.is_empty());
        for path in scenarios {
            let name = files.name(&path);
            assert!(is_plain_name(&name), "{name}");
        }
    }

    #[test]
    fn a_view_has_to_be_where_its_name_says() {
        let folder = Folder::new("name");
        let data = folder.data("data", &[("attack/a", "")]);
        fs::rename(data.join("attack/a.json"), data.join("attack/b.json")).unwrap();
        assert!(load(&data).err().unwrap().contains("attack/a"));
    }

    #[test]
    fn coverage_is_read_only_from_the_top() {
        let folder = Folder::new("coverage");
        let data = folder.data("data", &[("attack/a", "")]);
        assert!(load(&data).unwrap().coverage.is_none());
        let json = serde_json::to_string(&coverage()).unwrap();
        fs::write(data.join("coverage.json"), &json).unwrap();
        let loaded = load(&data).unwrap();
        assert_eq!(loaded.coverage, Some(Ok(coverage())));
        assert_eq!(loaded.views.len(), 1);
        // Anywhere else it's taken for a view, which it isn't.
        fs::rename(
            data.join("coverage.json"),
            data.join("attack/coverage.json"),
        )
        .unwrap();
        assert!(load(&data).is_err());
    }

    #[test]
    fn an_effect_cannot_name_a_path() {
        let folder = Folder::new("effect-name");
        let data = folder.data("data", &[("attack/a", "")]);
        let json = serde_json::to_string(&coverage()).unwrap();
        let json = json.replace("item:unused", "item:../../index");
        fs::write(data.join("coverage.json"), json).unwrap();
        let why = load(&data).unwrap().coverage.unwrap().unwrap_err();
        assert!(why.contains("isn't an effect with a plain name"), "{why}");
    }

    #[test]
    fn too_many_effects_are_refused() {
        let with = |count: usize| {
            let mut coverage = coverage();
            let effects = (0..count).map(|n| (format!("item:x{n}"), Effect::default()));
            coverage.exercised.effects = effects.collect();
            usable_effects(coverage)
        };
        assert!(with(MOST_EFFECTS).is_ok());
        assert!(with(MOST_EFFECTS + 1).unwrap_err().contains("too many"));
    }

    #[test]
    fn coverage_in_another_form_keeps_the_views() {
        let folder = Folder::new("coverage-form");
        let data = folder.data("data", &[("attack/a", "")]);
        fs::write(data.join("coverage.json"), "{\"x\\n::error::x\":1}").unwrap();
        let loaded = load(&data).unwrap();
        assert_eq!(loaded.views.len(), 1);
        let why = loaded.coverage.unwrap().unwrap_err();
        assert!(why.contains("::error::") && !why.contains('\n'), "{why}");
    }

    #[test]
    fn errors_stay_on_one_line() {
        let folder = Folder::new("error");
        let data = folder.data("data", &[("attack/a", "")]);
        let file = data.join("attack/a.json");
        let changed = fs::read_to_string(&file)
            .unwrap()
            .replacen('{', "{\"x\\n::error::x\":1,", 1);
        fs::write(&file, changed).unwrap();
        let why = load(&data).err().unwrap();
        assert!(why.contains("::error::") && !why.contains('\n'), "{why}");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused() {
        let folder = Folder::new("links");
        let data = folder.data("data", &[("attack/a", "")]);
        let elsewhere = folder.data("elsewhere", &[("attack/b", "")]);
        let link = data.join("turn");
        std::os::unix::fs::symlink(elsewhere.join("attack"), &link).unwrap();
        assert!(load(&data).is_err());
        fs::remove_file(&link).unwrap();
        assert!(load(&data).is_ok());
        std::os::unix::fs::symlink(elsewhere.join("attack/b.json"), data.join("b.json")).unwrap();
        assert!(load(&data).is_err());
    }

    #[test]
    fn too_much_data_is_refused() {
        let folder = Folder::new("limits");
        let data = folder.data("data", &[("attack/a", ""), ("attack/b", "")]);
        let size = fs::metadata(data.join("attack/a.json")).unwrap().len();
        // The folder counts too.
        let enough = Limits {
            entries: 3,
            file: size,
            total: size * 2,
        };
        assert_eq!(load_within(enough, &data).unwrap().views.len(), 2);
        let refused = |limits| load_within(limits, &data).err().unwrap();
        let entries = 2;
        assert!(refused(Limits { entries, ..enough }).contains("too many files"));
        let file = size - 1;
        assert!(refused(Limits { file, ..enough }).contains("is too big"));
        let total = size * 2 - 1;
        assert!(refused(Limits { total, ..enough }).contains("taken together"));
    }
}
