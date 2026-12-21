//! The pages around the battles' own: an overview, a list of battles, a list of effects and
//! a page for each effect. They're the same for `cargo xtask parity views` and the website.
//!
//! [`Contents`] says what a site holds. A pull request's site only has pages for battles
//! that differ from `main`'s, so the rest link there ([`Main`]), and its overview shows what
//! the pull request changes.
//!
//! In CI, what's in here can come from a pull request, and `main` publishes the pages. So all
//! text is escaped, and an address is only made from a name that's known to be plain: a
//! battle's, once `site/untrusted_views.rs` has checked it, or an effect's, by
//! [`effect_file`].

mod battles;
mod effects;
mod overview;

use std::path::Path;

use crate::disk::write_file;
use crate::exercised::Coverage;
use crate::view::View;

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
    /// What its scenarios test, if that's known.
    pub coverage: Option<&'a Coverage>,
}

/// What a site holds.
#[derive(Clone, Copy, Debug)]
pub struct Contents<'a> {
    /// Every battle, in order, including those whose page is on `main`'s site.
    pub battles: &'a [Entry],
    /// What the scenarios test, if that's known.
    pub coverage: Option<&'a Coverage>,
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

    /// The battles before and after this one in its folder.
    #[must_use]
    pub fn neighbours(&self, name: &str, top: &str) -> [Option<String>; 2] {
        let folder = |name: &str| name.split_once('/').map_or("", |(f, _)| f).to_owned();
        let near: Vec<_> = self
            .battles
            .iter()
            .filter(|entry| entry.folder() == folder(name))
            .collect();
        let Some(at) = near.iter().position(|entry| entry.name == name) else {
            return [None, None];
        };
        let address = |at: Option<usize>| {
            at.and_then(|at| near.get(at))
                .and_then(|entry| self.address(entry, top))
        };
        [address(at.checked_sub(1)), address(Some(at + 1))]
    }

    /// An effect as a link, or only its name if it has no page.
    #[must_use]
    pub fn effect(&self, effect: &str, top: &str) -> String {
        let name = crate::page::escape(self.coverage.map_or(effect, |c| c.name(effect)));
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

/// Writes every page but the battles' own, and the list that search uses.
///
/// # Errors
///
/// If one can't be written.
pub fn write(folder: &Path, contents: &Contents<'_>) -> Result<(), String> {
    let write = |file: &str, text: &str| write_file(&folder.join(file), text);
    write("index.html", &overview::page(contents))?;
    write("battles.html", &battles::page(contents))?;
    write("effects.html", &effects::list(contents))?;
    if let Some(coverage) = contents.coverage {
        for (file, page) in effects::pages(contents, coverage) {
            write(&file, &page)?;
        }
    }
    write("search.js", &search(contents))
}

/// Each effect's and battle's name, kind and address, as a script, since a page opened from
/// disk can't fetch data.
fn search(contents: &Contents<'_>) -> String {
    let effects = contents.coverage.into_iter().flat_map(|coverage| {
        coverage.exercised.effects.keys().filter_map(|effect| {
            let kind = effect.split(':').next().unwrap_or_default();
            Some([
                coverage.name(effect).to_owned(),
                kind.to_owned(),
                effect_file(effect)?,
            ])
        })
    });
    let battles = contents.battles.iter().filter_map(|entry| {
        let address = contents.address(entry, "")?;
        Some([entry.name.clone(), "battle".to_owned(), address])
    });
    let all: Vec<_> = effects.chain(battles).collect();
    let json = serde_json::to_string(&all).expect("names can be written");
    format!("window.PARITY={json};\n")
}

/// Filters a list with its buttons and box, and keeps them in the address, so that a list can
/// be linked to as it's shown. A button has `data-by` and `data-is`; a row, `data-<by>` with
/// the values it goes with. Sections with nothing left are hidden.
const LIST_SCRIPT: &str = "{const bs=[...document.querySelectorAll('[data-by]')],box=document.getElementById('filter'),rows=[...document.querySelectorAll('[data-row]')],on=new URLSearchParams(location.search),n=document.getElementById('shown');const show=()=>{const q=(on.get('q')||'').toLowerCase();let c=0;for(const r of rows){r.hidden=[...on].some(([k,v])=>k==='q'?!r.textContent.toLowerCase().includes(q):!(r.dataset[k]||'').split(' ').includes(v));c+=!r.hidden}for(const s of document.querySelectorAll('section'))s.hidden=!s.querySelector('[data-row]:not([hidden])');for(const b of bs)b.setAttribute('aria-pressed',(on.get(b.dataset.by)||'')===b.dataset.is);if(n)n.textContent=c+' shown'};for(const b of bs)b.onclick=()=>{b.dataset.is?on.set(b.dataset.by,b.dataset.is):on.delete(b.dataset.by);keep()};const keep=()=>{const s=on.toString();try{history.replaceState(null,'',s?'?'+s:location.pathname)}catch{}show()};if(box){box.value=on.get('q')||'';box.oninput=()=>{box.value?on.set('q',box.value):on.delete('q');keep()}}show()}";

/// A button of a list's filter. With nothing to be, it shows everything.
fn filter(by: &str, is: &str, text: &str, count: Option<usize>) -> String {
    let count = count.map_or_else(String::new, |count| format!(" {count}"));
    format!(
        "<button type=\"button\" data-by=\"{by}\" data-is=\"{is}\" aria-pressed=\"{}\">{text}{count}</button>",
        is.is_empty()
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::exercised::tests::coverage;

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
            coverage: None,
            main: Some(Main {
                site: "https://main.example",
                battles: &[],
                coverage: None,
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

    #[test]
    fn search_has_every_effect_and_battle() {
        let coverage = coverage();
        let battles = [entry("attack/a", "match", true)];
        let script = search(&Contents {
            battles: &battles,
            coverage: Some(&coverage),
            main: None,
        });
        assert!(script.starts_with("window.PARITY=[["));
        assert!(script.contains("[\"Drizzle\",\"ability\",\"effects/ability-drizzle.html\"]"));
        assert!(script.contains("[\"attack/a\",\"battle\",\"attack/a.html\"]"));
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
            "unported: rain",
        ];
        let text = words.iter().fold(json, |json, word| {
            assert!(json.contains(word), "{word}");
            json.replace(word, &bad.replace('"', "\\\""))
        });
        let coverage: Coverage = serde_json::from_str(&text).unwrap();
        let battles = [Entry {
            about: bad.to_owned(),
            verdict: bad.to_owned(),
            ..entry("turn/rain", "", true)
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
            ];
            pages.extend(effects::pages(&contents, &coverage).map(|(_, page)| page));
            assert_eq!(pages.len(), 5);
            for page in pages {
                assert!(!page.contains("<img") && !page.contains("\"'>"), "{page}");
            }
        }
    }
}
