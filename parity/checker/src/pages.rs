//! The pages around the battles' own: an overview, a list of battles, a list of effects with
//! a page for each, and a page for Showdown's battle engine. They're the same for `cargo xtask parity views` and the website.
//!
//! [`write_site`] is the one place that decides which battles get a page and where the rest
//! link, for all three kinds of site: the local viewer's, `main`'s and a pull request's. A
//! pull request's only has pages for battles that differ from `main`'s, so the rest link there
//! ([`OnMain`]), and its overview shows what the pull request changes. The pages themselves
//! are drawn from `Contents`, which has those decisions in it.
//!
//! In CI, what's in here can come from a pull request, and `main` publishes the pages. So all
//! text is escaped, and an address is only made from a name that's known to be plain: a
//! battle's, once `site/untrusted_views.rs` has checked it, or an effect's, by
//! [`effect_file`].

mod battles;
mod coverage_levels;
mod effects;
mod engine;
mod list_filter;
mod not_counted;
mod outcomes;
mod overview;
mod search;
mod status;

use std::collections::BTreeMap;
use std::path::Path;

use crate::coverage::Coverage;
use crate::disk::write_file;
use crate::frame::escape;
use crate::verdict::Verdict;
use crate::view::View;
use crate::view::html::{Around, html};

/// What `main` has, to make a pull request's site from.
#[derive(Clone, Copy, Debug)]
pub struct OnMain<'a> {
    /// Its site's address, without a slash at the end.
    pub site: &'a str,
    /// Its views, by name.
    pub views: &'a BTreeMap<String, View>,
    /// What its scenarios test, if that's known.
    pub coverage: Option<&'a Coverage>,
}

impl OnMain<'_> {
    /// Whether `main` has this view, exactly the same. Then its page there will do.
    #[must_use]
    pub fn has(&self, view: &View) -> bool {
        self.views.get(&view.name) == Some(view)
    }
}

/// Writes a whole site into a folder: a page for each view, unless `main` has the same one,
/// and the pages around them, which link to wherever each battle's page is.
///
/// # Errors
///
/// If a page can't be written.
pub fn write_site(
    folder: &Path,
    views: &[&View],
    coverage: Option<&Coverage>,
    main: Option<OnMain<'_>>,
) -> Result<(), String> {
    let gets_a_page = |view: &View| !main.is_some_and(|main| main.has(view));
    let battles: Vec<_> = views
        .iter()
        .map(|view| Entry::new(view, gets_a_page(view)))
        .collect();
    let main_battles: Vec<_> = main
        .iter()
        .flat_map(|main| main.views.values())
        .map(|view| Entry::new(view, false))
        .collect();
    let contents = Contents {
        battles: &battles,
        coverage,
        main: main.map(|main| Main {
            site: main.site,
            battles: &main_battles,
            coverage: main.coverage,
        }),
    };
    for view in views.iter().filter(|view| gets_a_page(view)) {
        write_battle(folder, view, &contents)?;
    }
    write_around(folder, &contents)
}

/// One battle, for lists.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    /// Its name, such as `attack/life-orb`. Its page is at this path, with `.html`.
    name: String,
    /// What it's for.
    about: String,
    /// How it went on the engine.
    verdict: Verdict,
    /// Whether its page is here, rather than on `main`'s site. Only [`write_site`] decides.
    here: bool,
}

impl Entry {
    /// A battle for a list.
    fn new(view: &View, here: bool) -> Self {
        Self {
            name: view.name.clone(),
            about: view.about.clone(),
            verdict: view.verdict.clone(),
            here,
        }
    }

    /// The folder it's in, or nothing.
    fn folder(&self) -> &str {
        self.name.split_once('/').map_or("", |(folder, _)| folder)
    }
}

/// [`OnMain`], with its battles as they're listed.
#[derive(Clone, Copy, Debug)]
struct Main<'a> {
    site: &'a str,
    battles: &'a [Entry],
    coverage: Option<&'a Coverage>,
}

/// What a site holds.
#[derive(Clone, Copy, Debug)]
struct Contents<'a> {
    /// Every battle, in order, including those whose page is on `main`'s site.
    battles: &'a [Entry],
    /// What the scenarios test, if that's known.
    coverage: Option<&'a Coverage>,
    /// What to compare with, for a pull request.
    main: Option<Main<'a>>,
}

impl Contents<'_> {
    /// Where a battle's page is, from a page whose way back to the top is `top`.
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
        entries.sort_by_key(|entry| (entry.verdict.kind(), entry.name.as_str()));
        entries
    }

    /// The battles before and after this one in its folder, as they're listed.
    fn neighbors(&self, name: &str, top: &str) -> [Option<String>; 2] {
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

    /// An effect as a link, or only its name if it has no page.
    fn effect(&self, effect: &str, top: &str) -> String {
        let name = escape(self.coverage.map_or(effect, |c| c.name(effect)));
        let known = self
            .coverage
            .is_some_and(|c| c.exercised.effects.contains_key(effect));
        match effect_file(effect).filter(|_| known) {
            Some(file) => format!("<a href=\"{top}{file}\">{name}</a>"),
            None => name,
        }
    }
}

/// Kinds of effect, as their names start, and as headings.
pub(crate) const KINDS: [(&str, &str); 4] = [
    ("ability", "Abilities"),
    ("item", "Items"),
    ("move", "Moves"),
    ("condition", "Conditions"),
];

/// Where an effect's page is, such as `effects/item-leftovers.html`. Only a known kind and a
/// plain id give one, since it becomes a path and an address.
#[must_use]
pub fn effect_file(effect: &str) -> Option<String> {
    let (kind, id) = effect.split_once(':')?;
    let plain = (1..=100).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let known = KINDS.iter().any(|(name, _)| *name == kind);
    (plain && known).then(|| format!("effects/{kind}-{id}.html"))
}

/// Writes a battle's page, with links to the effects it ran and the battles near it.
fn write_battle(folder: &Path, view: &View, contents: &Contents<'_>) -> Result<(), String> {
    let top = "../".repeat(view.name.matches('/').count());
    let effects = contents
        .coverage
        .map(|coverage| coverage.exercised.effects_in(&view.name))
        .unwrap_or_default();
    let [previous, next] = contents.neighbors(&view.name, &top);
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

/// Writes `main`'s status page into a folder, from the text of `status.md`.
///
/// # Errors
///
/// If it can't be written.
pub fn write_status_page(folder: &Path, markdown: &str) -> Result<(), String> {
    write_file(&folder.join("status.html"), &status::page(markdown))
}

/// Writes every page but the battles' own, and the list that search uses.
fn write_around(folder: &Path, contents: &Contents<'_>) -> Result<(), String> {
    let write = |file: &str, text: &str| write_file(&folder.join(file), text);
    write("index.html", &overview::page(contents))?;
    write("battles.html", &battles::page(contents))?;
    write("effects.html", &effects::list(contents))?;
    write("engine.html", &engine::page(contents))?;
    if let Some(coverage) = contents.coverage {
        for (file, page) in effects::pages(contents, coverage) {
            write(&file, &page)?;
        }
    }
    write("search.js", &search::script(contents))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::coverage::tests::coverage;
    use crate::verdict::tests::unported;

    pub(super) fn entry(name: &str, verdict: Verdict, here: bool) -> Entry {
        Entry {
            name: name.to_owned(),
            about: format!("about {name}"),
            verdict,
            here,
        }
    }

    #[test]
    fn a_battle_links_to_whichever_site_has_it() {
        let battles = [
            entry("attack/a", Verdict::Match, true),
            entry("attack/b", Verdict::Match, false),
            entry("turn/c", Verdict::Match, true),
        ];
        let contents = Contents {
            battles: &battles,
            coverage: None,
            main: Some(Main {
                site: "https://main.example",
                battles: &[],
                coverage: None,
            }),
        };
        let address = |at: usize| contents.address(&battles[at], "../");
        assert_eq!(address(0).unwrap(), "../attack/a.html");
        assert_eq!(address(1).unwrap(), "https://main.example/attack/b.html");
        // Only within a folder.
        assert_eq!(
            contents.neighbors("attack/b", "../"),
            [Some("../attack/a.html".to_owned()), None]
        );
    }

    #[test]
    fn only_plain_effects_have_a_page() {
        assert_eq!(
            effect_file("item:leftovers").unwrap(),
            "effects/item-leftovers.html"
        );
        for bad in [
            "item:",
            "item:../x",
            "other:x",
            "leftovers",
            "item:X",
            "item:<b>",
        ] {
            assert_eq!(effect_file(bad), None, "{bad}");
        }
    }

    /// Every page, with awkward text in each place a pull request could put it.
    #[test]
    fn no_text_in_the_data_can_add_to_a_page() {
        let bad = "\"'><img src=x>";
        let json = serde_json::to_string(&coverage()).unwrap();
        let words = [
            "Sets rain",
            "Drizzle",
            "gone/x",
            "onEnd",
            "return;",
            "onTakeItem",
            "abc1234",
            "nothing has it",
            "airlock",
            "move:taunt",
            "onHit",
            "throw;",
            "pokemon",
            "getNature",
            "unported: rain",
        ];
        let text = words.iter().fold(json, |json, word| {
            assert!(json.contains(word), "{word}");
            json.replace(word, &bad.replace('"', "\\\""))
        });
        let coverage: Coverage = serde_json::from_str(&text).unwrap();
        let battles = [Entry {
            about: bad.to_owned(),
            ..entry("turn/rain", unported(bad), true)
        }];
        let main = Main {
            site: "https://main.example",
            battles: &[],
            coverage: Some(&coverage),
        };
        for main in [None, Some(main)] {
            let contents = Contents {
                battles: &battles,
                coverage: Some(&coverage),
                main,
            };
            let mut pages = vec![
                overview::page(&contents),
                battles::page(&contents),
                effects::list(&contents),
                engine::page(&contents),
            ];
            pages.extend(effects::pages(&contents, &coverage).map(|(_, page)| page));
            assert_eq!(pages.len(), 6);
            for page in pages {
                assert!(!page.contains("<img") && !page.contains("\"'>"), "{page}");
            }
        }
    }
}
