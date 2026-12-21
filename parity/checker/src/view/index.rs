//! The index of views: one page listing every battle that has a page, grouped by
//! folder, with what each is for and the engine's verdict, linking to each, and to the
//! repo. A box at the top filters the list, hiding folders with nothing left in them;
//! that needs the page's small script.
//!
//! A pull request's site only has pages for the battles that differ from `main`'s, so
//! its index lists the others too, linking to the site for `main` ([`Elsewhere`]).

use std::collections::BTreeMap;
use std::fmt::Write;

use super::View;
use crate::coverage_page;
use crate::exercised::Exercised;
use crate::page::{REPO, escape};

/// One battle in the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its name, such as `attack/life-orb`. Its page is at this path, with `.html`.
    pub name: String,
    /// What it's for.
    pub about: String,
    /// The engine's verdict, as its first line.
    pub verdict: String,
    /// How many steps it has.
    pub steps: usize,
}

impl From<&View> for Entry {
    fn from(view: &View) -> Self {
        Self {
            name: view.name.clone(),
            about: view.about.clone(),
            verdict: view.verdict.clone(),
            steps: view.steps.len(),
        }
    }
}

/// What a pull request's index says about the battles it has no page for.
#[derive(Clone, Copy, Debug)]
pub struct Elsewhere<'a> {
    /// The address of the site for `main`, without a slash at the end.
    pub site: &'a str,
    /// Battles whose views are the same there.
    pub same: &'a [Entry],
    /// Battles that are only there.
    pub gone: &'a [Entry],
}

/// The index, as a page in the folder above the views. With `elsewhere`, the entries
/// are only those that differ from another site, and the rest link to it. With
/// `exercised`, it links to the coverage page, which has to be beside it.
#[must_use]
pub fn index(
    entries: &[Entry],
    elsewhere: Option<&Elsewhere<'_>>,
    exercised: Option<&Exercised>,
) -> String {
    let count = entries.len();
    let mut body = String::new();
    let about = if let Some(Elsewhere { site, same, gone }) = elsewhere {
        let from_main = format!("{site}/");
        let parts = [
            ("Different from main", "", entries),
            ("The same as on main", from_main.as_str(), *same),
            ("Only on main", from_main.as_str(), *gone),
        ];
        for (title, prefix, entries) in parts {
            if !entries.is_empty() {
                let _ = write!(body, "<h2 class=\"part\">{title}</h2>");
                sections(&mut body, entries, prefix);
            }
        }
        format!(
            "{count} battles that look different from <a href=\"{0}/index.html\">main's</a>. \
             The rest link there.",
            escape(site)
        )
    } else {
        sections(&mut body, entries, "");
        format!("{count} battles, step by step. Made by <code>cargo xtask parity views</code>.")
    };
    let coverage = exercised.map_or_else(String::new, |exercised| {
        format!(
            "<p><a href=\"{}\">What the scenarios test</a>: {} effects run in a scenario</p>\n",
            coverage_page::FILE,
            exercised.total()
        )
    });
    format!(
        "<!DOCTYPE html>
<html lang=\"en\"><head><meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>Parity views</title>
<style>{STYLE}</style></head><body>
<h1>Parity views</h1>
<p class=\"meta\">{about} <a href=\"{REPO}\">ps-engine on GitHub</a></p>
{coverage}<input id=\"filter\" type=\"search\" placeholder=\"Filter by name, what it's for or verdict\">
{body}
<script>{SCRIPT}</script>
</body></html>
"
    )
}

/// A table for each folder of battles. Each links to its page, whose address is
/// `prefix`, then its name.
fn sections(body: &mut String, entries: &[Entry], prefix: &str) {
    let mut groups: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        let group = entry.name.split_once('/').map_or("", |(group, _)| group);
        groups.entry(group).or_default().push(entry);
    }
    for (group, mut entries) in groups {
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let title = if group.is_empty() { "Other" } else { group };
        let _ = write!(
            body,
            "<section><h2>{}</h2><table><tr><th>Battle</th><th>What it's for</th><th>Engine</th><th>Steps</th></tr>",
            escape(title)
        );
        for entry in entries {
            let kind = entry.verdict.split(':').next().unwrap_or_default();
            let _ = write!(
                body,
                "<tr><td><a href=\"{prefix}{name}.html\">{name}</a></td><td>{about}</td>\
                 <td class=\"{kind}\">{verdict}</td><td class=\"n\">{steps}</td></tr>",
                prefix = escape(prefix),
                name = escape(&entry.name),
                about = escape(&entry.about),
                kind = escape(kind),
                verdict = escape(&entry.verdict),
                steps = entry.steps,
            );
        }
        body.push_str("</table></section>");
    }
}

const STYLE: &str = "
:root{--bg:#fff;--fg:#1d1d1f;--mute:#6e6e73;--line:#e5e5ea;--link:#0a66d8;--bad:#d70015;--good:#248a3d}
@media (prefers-color-scheme:dark){:root{--bg:#1c1c1e;--fg:#f2f2f7;--mute:#98989d;--line:#38383a;--link:#64a8ff;--bad:#ff6961;--good:#30d158}}
body{font:14px/1.45 system-ui,sans-serif;background:var(--bg);color:var(--fg);margin:0;padding:20px 24px 80px;max-width:1100px}
h1{font-size:20px;margin:0 0 4px}h2{font-size:16px;margin:24px 0 6px}h2.part{font-size:18px;margin-top:32px}.meta{color:var(--mute);margin:0 0 12px}
code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace}
#filter{width:100%;max-width:420px;padding:6px 10px;font:inherit;border:1px solid var(--line);border-radius:6px;background:var(--bg);color:var(--fg)}
table{width:100%;border-collapse:collapse}th{text-align:left;color:var(--mute);font-weight:600;font-size:12px}
th,td{padding:4px 8px;border-bottom:1px solid var(--line);vertical-align:top}
td:first-child{white-space:nowrap;font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:13px}
a{color:var(--link);text-decoration:none}a:hover{text-decoration:underline}
td.n{text-align:right;color:var(--mute)}td.match{color:var(--good)}td.mismatch{color:var(--bad);font-weight:600}td.unported{color:var(--mute)}
";

/// Hides battles that don't match the filter, and folders with none left.
const SCRIPT: &str = "const f=document.getElementById('filter');f.oninput=()=>{const q=f.value.toLowerCase();for(const s of document.querySelectorAll('section')){let any=false;for(const r of s.querySelectorAll('tr:not(:first-child)')){r.hidden=q&&!r.textContent.toLowerCase().includes(q);any||=!r.hidden}s.hidden=!any}}";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;

    fn entry(name: &str, verdict: &str) -> Entry {
        Entry {
            name: name.to_owned(),
            about: format!("about {name}"),
            verdict: verdict.to_owned(),
            steps: 3,
        }
    }

    #[test]
    fn battles_are_grouped_by_folder_and_linked() {
        let page = index(
            &[
                entry("turn/heal", "unported: battle start"),
                entry("attack/miss", "mismatch: step 2, log 4"),
                entry("attack/crit", "match"),
            ],
            None,
            Some(&coverage().exercised),
        );
        assert_eq!(page.matches("<section>").count(), 2);
        let attack = page.find("<h2>attack</h2>").unwrap();
        let turn = page.find("<h2>turn</h2>").unwrap();
        assert!(attack < turn);
        let crit = page.find("attack/crit.html").unwrap();
        let miss = page.find("attack/miss.html").unwrap();
        assert!(attack < crit && crit < miss && miss < turn);
        assert!(page.contains("<td class=\"mismatch\">mismatch: step 2, log 4</td>"));
        assert!(page.contains("3 battles"));
        assert!(page.contains("<a href=\"coverage.html\">") && page.contains("1 of 2 effects"));
        assert!(page.contains(&format!("<a href=\"{REPO}\">ps-engine on GitHub</a>")));
    }

    #[test]
    fn names_and_text_are_escaped() {
        let page = index(&[entry("attack/<x>", "match")], None, None);
        assert!(page.contains("attack/&lt;x&gt;.html"));
        assert!(!page.contains("<x>"));
    }

    #[test]
    fn a_pull_requests_index_links_to_main_for_the_rest() {
        let elsewhere = Elsewhere {
            site: "https://main.example",
            same: &[entry("turn/heal", "match")],
            gone: &[entry("random/0007", "mismatch: step 1, log 2")],
        };
        let page = index(&[entry("attack/crit", "match")], Some(&elsewhere), None);
        assert!(!page.contains("coverage.html"));
        assert!(page.contains("<a href=\"attack/crit.html\">attack/crit</a>"));
        assert!(page.contains("<a href=\"https://main.example/turn/heal.html\">turn/heal</a>"));
        assert!(page.contains("<a href=\"https://main.example/random/0007.html\">"));
        let at = |text: &str| page.find(text).unwrap();
        assert!(at(">Different from main<") < at(">The same as on main<"));
        assert!(at(">The same as on main<") < at(">Only on main<"));
    }
}
