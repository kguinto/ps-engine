//! The website of views that CI publishes: one for `main`, with every battle, and one
//! for each pull request, with the battles whose views it changes. The `parity-site.yml`
//! workflow runs this through `cargo xtask parity site`.
//!
//! It works from a folder of views saved as JSON, which the CI run being published
//! wrote. A pull request's CI runs the pull request's code, so nothing in that folder is
//! trusted, while this code comes from `main`:
//!
//! - A file's name becomes a path and part of an address, so only plain names are
//!   allowed ([`is_plain_name`]), and the view inside has to have the same name.
//! - Anything other than a folder or a JSON file, such as a link, is refused.
//! - What a view says is only ever text: `view/html.rs` escapes it. The comment on the
//!   pull request has names and counts, and nothing else from the data.
//! - Errors are quoted, since a line GitHub reads as a command could be hidden in one.
//!
//! A view that can't be read stops a site being made: publishing the rest would look
//! complete. That happens when a pull request changes what a view holds, since `main`'s
//! code reads it, so for a pull request it isn't a failure. The comment explains it.
//!
//! Only what a view holds is compared. A pull request that only changes how pages look
//! has no views that differ.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

use crate::files::{read_json, write_file};
use crate::view::index::{Elsewhere, Entry, index};
use crate::view::{View, html};

/// Views by name.
type Views = BTreeMap<String, View>;

/// How many battles a comment names before it only counts them.
const NAMED: usize = 20;

/// Where the sites are, without a slash at the end.
#[derive(Clone, Copy, Debug)]
pub struct Addresses<'a> {
    /// The pull request's site.
    pub preview: &'a str,
    /// The site for `main`.
    pub main: &'a str,
}

/// Makes the site for `main` in `folder`, from the views in `data`.
///
/// # Errors
///
/// If a view can't be read, there are none, or `folder` already has something in it.
pub fn main(data: &Path, folder: &Path) -> Result<(), String> {
    let views = load(data)?;
    write_site(folder, views.values(), None)
}

/// Makes a pull request's site in `folder`, from the views in `data`, and gives the
/// text of the comment to put on it. `main_data` has the views `main` has, if they
/// could be found; otherwise, or if they can't be read, every battle gets a page.
///
/// If the pull request's own views can't be read, no site is made, and the comment says
/// why.
///
/// # Errors
///
/// If `folder` already has something in it, or can't be written.
pub fn preview(
    data: &Path,
    main_data: Option<&Path>,
    folder: &Path,
    addresses: Addresses<'_>,
) -> Result<String, String> {
    let views = match load(data) {
        Ok(views) => views,
        Err(why) => {
            println!("no site: {why}");
            return Ok(UNREADABLE.to_owned());
        }
    };
    let main = main_data.and_then(|data| {
        load(data)
            .map_err(|why| println!("main's views can't be compared with: {why}"))
            .ok()
    });
    let Some(main) = main else {
        write_site(folder, views.values(), None)?;
        return Ok(comment_without_main(&views, addresses));
    };
    let changes = Changes::new(&views, &main);
    let entries = |views: &[&View]| views.iter().copied().map(Entry::from).collect::<Vec<_>>();
    let elsewhere = Elsewhere {
        site: addresses.main,
        same: &entries(&changes.same),
        gone: &entries(&changes.gone),
    };
    write_site(folder, changes.different.iter().copied(), Some(&elsewhere))?;
    Ok(changes.comment(&main, addresses))
}

/// How a pull request's views differ from `main`'s.
struct Changes<'a> {
    /// New, or not the same as on `main`.
    different: Vec<&'a View>,
    /// The same.
    same: Vec<&'a View>,
    /// Only on `main`.
    gone: Vec<&'a View>,
}

impl<'a> Changes<'a> {
    fn new(views: &'a Views, main: &'a Views) -> Self {
        let (same, different) = views
            .values()
            .partition(|view| main.get(&view.name) == Some(*view));
        let gone = main
            .values()
            .filter(|view| !views.contains_key(&view.name))
            .collect();
        Self {
            different,
            same,
            gone,
        }
    }

    fn comment(&self, main: &Views, addresses: Addresses<'_>) -> String {
        let Addresses {
            preview,
            main: site,
        } = addresses;
        let mut text = HEADING.to_owned();
        if self.different.is_empty() {
            let _ = writeln!(
                text,
                "No battle's view changed: all {} are the same as on [`main`'s site]({site}/).",
                self.same.len()
            );
        } else {
            let _ = writeln!(
                text,
                "**[See what changed]({preview}/)**: {} of {} battles look different from \
                 [`main`'s]({site}/).\n",
                self.different.len(),
                self.different.len() + self.same.len()
            );
            list(&mut text, &self.different, |name| {
                let new = if main.contains_key(name) {
                    ""
                } else {
                    " (not on `main`)"
                };
                format!("[`{name}`]({preview}/{name}.html){new}")
            });
        }
        if !self.gone.is_empty() {
            let _ = writeln!(text, "\nOnly on `main`:\n");
            list(&mut text, &self.gone, |name| {
                format!("[`{name}`]({site}/{name}.html)")
            });
        }
        text
    }
}

const HEADING: &str = "### Parity views\n\n";

const UNREADABLE: &str = "\
### Parity views

No preview: `main`'s viewer can't read the views this pull request's CI made. Previews \
are always drawn by `main`'s code.

That's expected if this pull request changes what a view holds. If `main` changed that \
since CI ran here, running CI again fixes it. Otherwise, this workflow run's log says what \
it couldn't read. To see the views, run `cargo xtask parity views` on the branch.
";

/// The comment when there's nothing to compare with.
fn comment_without_main(views: &Views, addresses: Addresses<'_>) -> String {
    format!(
        "{HEADING}**[See every battle]({}/)**: all {}, because `main`'s views couldn't be found \
         or read to compare with. They're kept for 90 days, and made again on each push to \
         `main`.\n",
        addresses.preview,
        views.len()
    )
}

/// Lists views, up to a limit, and how many more there are.
fn list(text: &mut String, views: &[&View], item: impl Fn(&str) -> String) {
    for view in views.iter().take(NAMED) {
        let _ = writeln!(text, "- {}", item(&view.name));
    }
    if let Some(more) = views.len().checked_sub(NAMED).filter(|more| *more > 0) {
        let _ = writeln!(text, "- and {more} more");
    }
}

/// Writes a page for each view, and the index.
fn write_site<'a>(
    folder: &Path,
    views: impl Iterator<Item = &'a View>,
    elsewhere: Option<&Elsewhere<'_>>,
) -> Result<(), String> {
    // Anything already there would be published too.
    if fs::read_dir(folder).is_ok_and(|mut files| files.next().is_some()) {
        return Err(format!("{} isn't empty", folder.display()));
    }
    let mut entries = Vec::new();
    for view in views {
        let page = html::html(view, html::Options::default());
        write_file(&folder.join(format!("{}.html", view.name)), &page)?;
        entries.push(Entry::from(view));
    }
    write_file(&folder.join("index.html"), &index(&entries, elsewhere))
}

/// Whether a view's name can be used as a path and in an address: folders and a name,
/// each made of small letters, digits and hyphens. So there's no `..`, nothing starts at
/// the top of the disk, and nothing is a file Cloudflare treats specially, such as
/// `_worker.js`. `index` is taken by the index.
#[must_use]
pub fn is_plain_name(name: &str) -> bool {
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
fn load(folder: &Path) -> Result<Views, String> {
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
    use super::*;
    use crate::files::{Files, json_files};
    use crate::view::tests::view;
    use std::path::PathBuf;

    const ADDRESSES: Addresses<'_> = Addresses {
        preview: "https://pr-7.example",
        main: "https://example",
    };

    /// A folder of its own for a test, deleted afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let name = format!("parity-site-{}-{test}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        /// Saves views in a folder inside it, each with what it's for.
        fn data(&self, name: &str, views: &[(&str, &str)]) -> PathBuf {
            let folder = self.0.join(name);
            fs::create_dir_all(&folder).unwrap();
            for (name, about) in views {
                let view = View {
                    name: (*name).to_owned(),
                    about: (*about).to_owned(),
                    ..view()
                };
                let json = serde_json::to_string(&view).unwrap();
                write_file(&folder.join(format!("{name}.json")), &json).unwrap();
            }
            folder
        }

        fn site(&self) -> PathBuf {
            self.0.join("site")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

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
    fn mains_site_has_every_battle() {
        let folder = Folder::new("main");
        let data = folder.data("data", &[("attack/a", ""), ("turn/b", "")]);
        main(&data, &folder.site()).unwrap();
        for page in ["index.html", "attack/a.html", "turn/b.html"] {
            assert!(folder.site().join(page).exists(), "{page}");
        }
        assert!(json_files(&folder.site()).unwrap().is_empty());
        // A second one would mix with it.
        assert!(main(&data, &folder.site()).is_err());
    }

    #[test]
    fn a_preview_has_only_what_changed() {
        let folder = Folder::new("preview");
        let main = [
            ("attack/a", ""),
            ("attack/b", "before"),
            ("random/0007", ""),
        ];
        let main = folder.data("main", &main);
        let data = [("attack/a", ""), ("attack/b", "after"), ("attack/new", "")];
        let data = folder.data("data", &data);
        let comment = preview(&data, Some(&main), &folder.site(), ADDRESSES).unwrap();
        let has = |page: &str| folder.site().join(page).exists();
        assert!(has("attack/b.html") && has("attack/new.html"));
        assert!(!has("attack/a.html") && !has("random/0007.html"));
        let index = fs::read_to_string(folder.site().join("index.html")).unwrap();
        assert!(index.contains("\"https://example/attack/a.html\""));
        assert!(index.contains("\"https://example/random/0007.html\""));
        assert!(comment.contains("2 of 3 battles"), "{comment}");
        assert!(comment.contains("- [`attack/b`](https://pr-7.example/attack/b.html)\n"));
        assert!(comment.contains("attack/new.html) (not on `main`)\n"));
        assert!(comment.contains("- [`random/0007`](https://example/random/0007.html)\n"));
        assert!(!comment.contains("attack/a"));
    }

    #[test]
    fn a_preview_with_no_changes_still_has_an_index() {
        // It replaces what an earlier push may have published.
        let folder = Folder::new("same");
        let main = folder.data("main", &[("attack/a", "")]);
        let data = folder.data("data", &[("attack/a", "")]);
        let comment = preview(&data, Some(&main), &folder.site(), ADDRESSES).unwrap();
        assert!(folder.site().join("index.html").exists());
        assert!(!folder.site().join("attack").exists());
        assert!(comment.contains("No battle's view changed"), "{comment}");
        assert!(!comment.contains(ADDRESSES.preview));
    }

    #[test]
    fn without_mains_views_a_preview_has_every_battle() {
        let folder = Folder::new("alone");
        let data = folder.data("data", &[("attack/a", ""), ("attack/b", "")]);
        let comment = preview(&data, None, &folder.site(), ADDRESSES).unwrap();
        assert!(folder.site().join("attack/a.html").exists());
        assert!(comment.contains("all 2"), "{comment}");

        // The same if they're there but in another form.
        let main = folder.data("main", &[]);
        write_file(&main.join("attack/a.json"), "{\"name\":\"attack/a\"}").unwrap();
        let site = folder.0.join("other");
        let again = preview(&data, Some(&main), &site, ADDRESSES).unwrap();
        assert_eq!(again, comment);
    }

    #[test]
    fn views_in_another_form_give_a_comment_and_no_site() {
        let folder = Folder::new("form");
        let data = folder.data("data", &[("attack/a", ""), ("attack/b", "")]);
        let file = data.join("attack/b.json");
        let changed = fs::read_to_string(&file)
            .unwrap()
            .replacen('{', "{\"added\":1,", 1);
        fs::write(&file, changed).unwrap();
        let comment = preview(&data, None, &folder.site(), ADDRESSES).unwrap();
        assert!(comment.contains("No preview"));
        assert!(!folder.site().exists());
        // For main, it's a failure.
        assert!(main(&data, &folder.site()).is_err());
        assert!(!folder.site().exists());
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
