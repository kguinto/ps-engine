//! The pages around the battles' own: an overview and a list of battles. They're the same for
//! `cargo xtask parity views` and the website.
//!
//! [`Contents`] says what a site holds. A pull request's site only has pages for battles
//! that differ from `main`'s, so the rest link there ([`Main`]), and its overview shows what
//! the pull request changes.
//!
//! In CI, what's in here can come from a pull request, and `main` publishes the pages. So all
//! text is escaped, and an address is only made from a battle's name once
//! `site/untrusted_views.rs` has checked that it's plain.

mod battles;
mod list_filter;
mod overview;
mod search;

use std::path::Path;

use crate::disk::write_file;
use crate::view::View;
use crate::view::html::{Around, html};

/// One battle, for lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its name, such as `attack/life-orb`. Its page is at this path, with `.html`.
    pub name: String,
    /// What it's for.
    pub about: String,
    /// The engine's verdict, as its first line.
    pub verdict: String,
    /// Whether its page is here, rather than on `main`'s site.
    pub here: bool,
}

impl Entry {
    /// A battle for a list.
    #[must_use]
    pub fn new(view: &View, here: bool) -> Self {
        Self {
            name: view.name.clone(),
            about: view.about.clone(),
            verdict: view.verdict.clone(),
            here,
        }
    }

    /// `match`, `mismatch` or `unported`.
    fn kind(&self) -> &str {
        self.verdict.split(':').next().unwrap_or_default()
    }

    /// The folder it's in, or nothing.
    fn folder(&self) -> &str {
        self.name.split_once('/').map_or("", |(folder, _)| folder)
    }
}

/// What `main` has, for a pull request's site.
#[derive(Clone, Copy, Debug)]
pub struct Main<'a> {
    /// Its site's address, without a slash at the end.
    pub site: &'a str,
    /// Its battles.
    pub battles: &'a [Entry],
}

/// What a site holds.
#[derive(Clone, Copy, Debug)]
pub struct Contents<'a> {
    /// Every battle, in order, including those whose page is on `main`'s site.
    pub battles: &'a [Entry],
    /// What to compare with, for a pull request.
    pub main: Option<Main<'a>>,
}

impl Contents<'_> {
    /// Where a battle's page is, from a page whose way back to the top is `top`.
    #[must_use]
    pub fn battle(&self, name: &str, top: &str) -> Option<String> {
        let entry = self.battles.iter().find(|entry| entry.name == name)?;
        self.address(entry, top)
    }

    fn address(&self, entry: &Entry, top: &str) -> Option<String> {
        if entry.here {
            Some(format!("{top}{}.html", entry.name))
        } else {
            self.main
                .map(|main| format!("{}/{}.html", main.site, entry.name))
        }
    }

    /// The battles in a folder, in the order they're listed: those that differ from Showdown
    /// first, then by name.
    fn in_folder(&self, folder: &str) -> Vec<&Entry> {
        let mut entries: Vec<_> = self
            .battles
            .iter()
            .filter(|entry| entry.folder() == folder)
            .collect();
        entries.sort_by_key(|entry| (battles::rank(entry.kind()), entry.name.as_str()));
        entries
    }

    /// The battles before and after this one in its folder, as they're listed.
    #[must_use]
    pub fn neighbours(&self, name: &str, top: &str) -> [Option<String>; 2] {
        let Some(this) = self.battles.iter().find(|entry| entry.name == name) else {
            return [None, None];
        };
        let near = self.in_folder(this.folder());
        let at = near.iter().take_while(|entry| entry.name != name).count();
        let address = |at: Option<usize>| {
            at.and_then(|at| near.get(at))
                .and_then(|entry| self.address(entry, top))
        };
        [address(at.checked_sub(1)), address(Some(at + 1))]
    }
}

/// Writes a battle's page, with links to the battles near it.
///
/// # Errors
///
/// If it can't be written.
pub fn write_battle(folder: &Path, view: &View, contents: &Contents<'_>) -> Result<(), String> {
    let top = "../".repeat(view.name.matches('/').count());
    let [previous, next] = contents.neighbours(&view.name, &top);
    let around = Around { previous, next };
    write_file(
        &folder.join(format!("{}.html", view.name)),
        &html(view, &around),
    )
}

/// Writes every page but the battles' own, and the list that search uses.
///
/// # Errors
///
/// If one can't be written.
pub fn write(folder: &Path, contents: &Contents<'_>) -> Result<(), String> {
    let write = |file: &str, text: &str| write_file(&folder.join(file), text);
    write("index.html", &overview::page(contents))?;
    write("battles.html", &battles::page(contents))?;
    write("search.js", &search::script(contents))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn entry(name: &str, verdict: &str, here: bool) -> Entry {
        Entry {
            name: name.to_owned(),
            about: format!("about {name}"),
            verdict: verdict.to_owned(),
            here,
        }
    }

    #[test]
    fn a_battle_links_to_whichever_site_has_it() {
        let battles = [
            entry("attack/a", "match", true),
            entry("attack/b", "match", false),
            entry("turn/c", "match", true),
        ];
        let contents = Contents {
            battles: &battles,
            main: Some(Main {
                site: "https://main.example",
                battles: &[],
            }),
        };
        let address = |name| contents.battle(name, "../");
        assert_eq!(address("attack/a").unwrap(), "../attack/a.html");
        assert_eq!(
            address("attack/b").unwrap(),
            "https://main.example/attack/b.html"
        );
        assert_eq!(address("attack/gone"), None);
        // Only within a folder.
        assert_eq!(
            contents.neighbours("attack/b", "../"),
            [Some("../attack/a.html".to_owned()), None]
        );
    }

    /// Every page, with awkward text in each place a pull request could put it.
    #[test]
    fn no_text_in_the_data_can_add_to_a_page() {
        let bad = "\"'><img src=x>";
        let battles = [Entry {
            about: bad.to_owned(),
            verdict: format!("unported: {bad}"),
            ..entry("turn/rain", "", true)
        }];
        let main = Main {
            site: "https://main.example",
            battles: &[],
        };
        for main in [None, Some(main)] {
            let contents = Contents {
                battles: &battles,
                main,
            };
            for page in [overview::page(&contents), battles::page(&contents)] {
                assert!(page.contains("&lt;img"));
                assert!(!page.contains("<img") && !page.contains("\"'>"), "{page}");
            }
        }
    }
}
