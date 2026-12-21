//! The website of views that CI publishes: one for `main`, with every battle, and one
//! for each pull request, with the battles whose views it changes. The `parity-site.yml`
//! workflow runs this through `cargo xtask parity site`, and publishes `main`'s at
//! <https://ps-engine-parity.pages.dev>.
//!
//! It works from a folder of views saved as JSON, which the CI run being published
//! wrote. A pull request's CI runs the pull request's code, so nothing in that folder is
//! trusted, while this code comes from `main`. `site/untrusted_views.rs` reads it, and
//! only lets through views with plain names. After that, what a view says is only ever
//! text: `view/html.rs` escapes it, and the comment on the pull request has names and
//! counts, and nothing else from the data.
//!
//! A view that can't be read stops a site being made: publishing the rest would look
//! complete. That happens when a pull request changes what a view holds, since `main`'s
//! code reads it, so for a pull request it isn't a failure. The comment explains it.
//! Coverage that can't be read only costs a pull request its effect pages.
//!
//! Both have every effect's page (`pages/effects.rs`) if the folder has the data for them, not
//! only the ones a pull request changes. Its battles that are the same as `main`'s link there.
//!
//! Only what a view holds is compared. A pull request that only changes how pages look
//! has no views that differ.

mod untrusted_views;

use std::fmt::Write;
use std::fs;
use std::path::Path;

use crate::disk::write_file;
use crate::pages::{self, Contents, Entry, Main};
use crate::view::View;
use crate::view::html::{Around, html};
use untrusted_views::{Data, Views, load};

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
/// If a view or the coverage can't be read, there are no views, or `folder` already has
/// something in it.
pub fn main(data: &Path, folder: &Path) -> Result<(), String> {
    let Data { views, coverage } = load(data)?;
    let coverage = coverage.transpose()?;
    let battles: Vec<_> = views.values().map(|view| Entry::new(view, true)).collect();
    let contents = Contents {
        battles: &battles,
        coverage: coverage.as_ref(),
        main: None,
    };
    write_site(folder, views.values(), &contents)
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
    let Data { views, coverage } = match load(data) {
        Ok(data) => data,
        Err(why) => {
            println!("no site: {why}");
            return Ok(UNREADABLE.to_owned());
        }
    };
    let (coverage, unreadable) = match coverage {
        Some(Err(why)) => {
            println!("no effect pages: {why}");
            (None, true)
        }
        coverage => (coverage.and_then(Result::ok), false),
    };
    let main = main_data.and_then(|data| {
        load(data)
            .map_err(|why| println!("main's views can't be compared with: {why}"))
            .ok()
    });
    let Some(main) = main else {
        let battles: Vec<_> = views.values().map(|view| Entry::new(view, true)).collect();
        let contents = Contents {
            battles: &battles,
            coverage: coverage.as_ref(),
            main: None,
        };
        write_site(folder, views.values(), &contents)?;
        let mut comment = comment_without_main(&views, addresses);
        if unreadable {
            comment += NO_COVERAGE;
        }
        return Ok(comment);
    };
    let changes = Changes::new(&views, &main.views);
    let main_coverage = main.coverage.and_then(Result::ok);
    let main_battles: Vec<_> = main.views.values().map(|v| Entry::new(v, false)).collect();
    let battles: Vec<_> = views
        .values()
        .map(|view| Entry::new(view, changes.different.contains(&view)))
        .collect();
    let contents = Contents {
        battles: &battles,
        coverage: coverage.as_ref(),
        main: Some(Main {
            site: addresses.main,
            battles: &main_battles,
            coverage: main_coverage.as_ref(),
        }),
    };
    write_site(folder, changes.different.iter().copied(), &contents)?;
    let mut comment = changes.comment(&main.views, addresses);
    if unreadable {
        comment += NO_COVERAGE;
    } else if coverage.is_some() && coverage != main_coverage {
        let _ = writeln!(
            comment,
            "\n[What the scenarios test]({}/effects.html) isn't the same as on `main`.",
            addresses.preview
        );
    }
    Ok(comment)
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
                "No battle's view changed: all {} are the same as on [`main`'s site]({site}/). \
                 [This pull request's site]({preview}/) only links there.",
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

If an earlier push has a preview, it's still up, but it's out of date.
";

const NO_COVERAGE: &str = "
There are no effect pages: `main`'s code can't read the coverage data this pull request's CI \
made. That's expected if this pull request changes what it holds.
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

/// Writes a page for each view, and the pages around them.
fn write_site<'a>(
    folder: &Path,
    views: impl Iterator<Item = &'a View>,
    contents: &Contents<'_>,
) -> Result<(), String> {
    // Anything already there would be published too.
    if fs::read_dir(folder).is_ok_and(|mut files| files.next().is_some()) {
        return Err(format!("{} isn't empty", folder.display()));
    }
    for view in views {
        write_battle(folder, view, contents)?;
    }
    pages::write(folder, contents)
}

/// Writes a battle's page, with links to the effects it ran and the battles near it.
///
/// # Errors
///
/// If it can't be written.
pub fn write_battle(folder: &Path, view: &View, contents: &Contents<'_>) -> Result<(), String> {
    let top = "../".repeat(view.name.matches('/').count());
    let effects = contents
        .coverage
        .map(|coverage| coverage.exercised.effects_in(&view.name))
        .unwrap_or_default();
    let [previous, next] = contents.neighbours(&view.name, &top);
    let around = Around {
        previous,
        next,
        ..Around::effects(&effects, |effect| contents.effect(effect, &top))
    };
    write_file(
        &folder.join(format!("{}.html", view.name)),
        &html(view, &around),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::json_files;
    use crate::exercised::tests::coverage;
    use crate::view::tests::view;
    use std::path::PathBuf;

    const ADDRESSES: Addresses<'_> = Addresses {
        preview: "https://pr-7.example",
        main: "https://example",
    };

    /// A folder of its own for a test, deleted afterwards.
    pub(super) struct Folder(pub(super) PathBuf);

    impl Folder {
        pub(super) fn new(test: &str) -> Self {
            let name = format!("parity-site-{}-{test}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        /// Saves views in a folder inside it, each with what it's for.
        pub(super) fn data(&self, name: &str, views: &[(&str, &str)]) -> PathBuf {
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
    fn mains_site_has_every_battle() {
        let folder = Folder::new("main");
        let data = folder.data("data", &[("attack/a", ""), ("turn/b", "")]);
        main(&data, &folder.site()).unwrap();
        for page in ["index.html", "battles.html", "attack/a.html", "turn/b.html"] {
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
        let read = |page: &str| fs::read_to_string(folder.site().join(page)).unwrap();
        assert!(read("battles.html").contains("\"https://example/attack/a.html\""));
        let overview = read("index.html");
        assert!(overview.contains("changes 3 battles"));
        assert!(overview.contains("\"https://example/random/0007.html\""));
        assert!(comment.contains("2 of 3 battles"), "{comment}");
        assert!(comment.contains("- [`attack/b`](https://pr-7.example/attack/b.html)\n"));
        assert!(comment.contains("attack/new.html) (not on `main`)\n"));
        assert!(comment.contains("- [`random/0007`](https://example/random/0007.html)\n"));
        assert!(!comment.contains("attack/a"));
    }

    #[test]
    fn effect_pages_link_to_whichever_site_has_a_battle() {
        let folder = Folder::new("coverage");
        let main = folder.data("main", &[("turn/rain", ""), ("attack/a", "")]);
        let data = folder.data("data", &[("turn/rain", ""), ("attack/a", "new")]);
        let mut coverage = coverage();
        let drizzle = coverage.exercised.effects.get_mut("ability:drizzle");
        drizzle.unwrap().scenarios.push("attack/a".to_owned());
        let json = serde_json::to_string(&coverage).unwrap();
        fs::write(data.join("coverage.json"), &json).unwrap();
        let comment = preview(&data, Some(&main), &folder.site(), ADDRESSES).unwrap();
        assert!(
            comment.contains("(https://pr-7.example/effects.html)"),
            "{comment}"
        );
        let read = |page: &str| fs::read_to_string(folder.site().join(page)).unwrap();
        let page = read("effects/ability-drizzle.html");
        assert!(page.contains("<a href=\"../attack/a.html\">"));
        assert!(page.contains("<a href=\"https://example/turn/rain.html\">"));
        assert!(page.contains("<p>gone/x</p>"));
        assert!(read("search.js").contains("https://example/turn/rain.html"));
        assert!(read("attack/a.html").contains("../effects/ability-drizzle.html\">Drizzle</a>"));

        // In another form, only the effect pages are lost.
        fs::write(data.join("coverage.json"), "{}").unwrap();
        let site = folder.0.join("form");
        for main in [Some(main.as_path()), None] {
            let _ = fs::remove_dir_all(&site);
            let comment = preview(&data, main, &site, ADDRESSES).unwrap();
            assert!(comment.contains("no effect pages"), "{comment}");
            assert!(site.join("attack/a.html").exists());
            assert!(!site.join("effects").exists());
        }
        assert!(super::main(&data, &folder.0.join("main-site")).is_err());
        fs::write(data.join("coverage.json"), &json).unwrap();

        // With the same on main, the comment doesn't mention it.
        fs::write(main.join("coverage.json"), &json).unwrap();
        let site = folder.0.join("again");
        let comment = preview(&data, Some(&main), &site, ADDRESSES).unwrap();
        assert!(!comment.contains("effects.html"), "{comment}");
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
        assert!(comment.contains("(https://pr-7.example/)"), "{comment}");
        assert!(comment.contains("(https://example/)"), "{comment}");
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
        assert!(comment.contains("out of date"));
        assert!(!folder.site().exists());
        // For main, it's a failure.
        assert!(main(&data, &folder.site()).is_err());
        assert!(!folder.site().exists());
    }
}
