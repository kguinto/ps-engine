//! Reads the views a site is made from, without trusting them.
//!
//! The folder comes from a CI run, and a pull request's CI runs the pull request's code.
//! So it can hold anything, while this runs with `main`'s code:
//!
//! - A file's name becomes a path and part of an address, so only plain names are
//!   allowed ([`is_plain_name`]), and the view inside has to have the same name.
//! - Anything other than a folder or a JSON file, such as a link, is refused.
//! - Errors are quoted, since a line GitHub reads as a command could be hidden in one.
//!
//! One bad file refuses the whole folder. What the views say isn't checked, so whatever
//! uses them has to treat it as text.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::files::read_json;
use crate::view::View;

/// Views by name.
pub(super) type Views = BTreeMap<String, View>;

/// Whether a view's name can be used as a path and in an address: folders and a name,
/// each made of small letters, digits and hyphens. So there's no `..`, nothing starts at
/// the top of the disk, and nothing is a file Cloudflare treats specially, such as
/// `_worker.js`. `index` is taken by the index.
fn is_plain_name(name: &str) -> bool {
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    name.len() <= 200 && name.split('/').all(plain) && name.split('/').next_back() != Some("index")
}

/// Reads every view in a folder. All of them have to be right.
pub(super) fn load(folder: &Path) -> Result<Views, String> {
    let mut views = Views::new();
    load_folder(folder, "", &mut views)?;
    if views.is_empty() {
        return Err("there are no views".to_owned());
    }
    Ok(views)
}

/// Reads the views in a folder and those inside it. `prefix` is where it is in the top
/// one, such as `attack/`.
fn load_folder(folder: &Path, prefix: &str, views: &mut Views) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{prefix:?}: {e}");
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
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
            load_folder(&entry.path(), &format!("{name}/"), views)?;
            continue;
        }
        let view: View = read_json(&entry.path()).map_err(|e| format!("{e:?}"))?;
        if view.name != name {
            return Err(format!("{name} holds a view named {:?}", view.name));
        }
        views.insert(name.to_owned(), view);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::Folder;
    use super::*;
    use crate::files::Files;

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
            "attack/x\n::error::",
            "javascript:x",
            &long,
        ] {
            assert!(!is_plain_name(name), "{name}");
        }
    }

    #[test]
    fn every_scenario_in_the_repo_has_a_plain_name() {
        let files = Files::find().unwrap();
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
        assert!(load(&data).unwrap_err().contains("attack/a"));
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
        let why = load(&data).unwrap_err();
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
}
