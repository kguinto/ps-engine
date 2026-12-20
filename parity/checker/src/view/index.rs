//! The index of views: one page listing every battle that has a page, grouped by
//! folder, with what each is for and the engine's verdict, linking to each. A box at
//! the top filters the list, hiding folders with nothing left in them; that needs the
//! page's small script.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::View;
use super::html::escape;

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

/// The index, as a page in the folder above the views.
#[must_use]
pub fn index(entries: &[Entry]) -> String {
    let mut groups: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        let group = entry.name.split_once('/').map_or("", |(group, _)| group);
        groups.entry(group).or_default().push(entry);
    }
    let mut body = String::new();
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
                "<tr><td><a href=\"{href}.html\">{name}</a></td><td>{about}</td>\
                 <td class=\"{kind}\">{verdict}</td><td class=\"n\">{steps}</td></tr>",
                href = escape(&entry.name),
                name = escape(&entry.name),
                about = escape(&entry.about),
                kind = escape(kind),
                verdict = escape(&entry.verdict),
                steps = entry.steps,
            );
        }
        body.push_str("</table></section>");
    }
    format!(
        "<!DOCTYPE html>
<html lang=\"en\"><head><meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>Parity views</title>
<style>{STYLE}</style></head><body>
<h1>Parity views</h1>
<p class=\"meta\">{count} battles, step by step. Made by <code>cargo xtask parity views</code>.</p>
<input id=\"filter\" type=\"search\" placeholder=\"Filter by name, what it's for or verdict\">
{body}
<script>{SCRIPT}</script>
</body></html>
",
        count = entries.len(),
    )
}

const STYLE: &str = "
:root{--bg:#fff;--fg:#1d1d1f;--mute:#6e6e73;--line:#e5e5ea;--link:#0a66d8;--bad:#d70015;--good:#248a3d}
@media (prefers-color-scheme:dark){:root{--bg:#1c1c1e;--fg:#f2f2f7;--mute:#98989d;--line:#38383a;--link:#64a8ff;--bad:#ff6961;--good:#30d158}}
body{font:14px/1.45 system-ui,sans-serif;background:var(--bg);color:var(--fg);margin:0;padding:20px 24px 80px;max-width:1100px}
h1{font-size:20px;margin:0 0 4px}h2{font-size:16px;margin:24px 0 6px}.meta{color:var(--mute);margin:0 0 12px}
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
        let page = index(&[
            entry("turn/heal", "unported: battle start"),
            entry("attack/miss", "mismatch: step 2, log 4"),
            entry("attack/crit", "match"),
        ]);
        assert_eq!(page.matches("<section>").count(), 2);
        let attack = page.find("<h2>attack</h2>").unwrap();
        let turn = page.find("<h2>turn</h2>").unwrap();
        assert!(attack < turn);
        let crit = page.find("attack/crit.html").unwrap();
        let miss = page.find("attack/miss.html").unwrap();
        assert!(attack < crit && crit < miss && miss < turn);
        assert!(page.contains("<td class=\"mismatch\">mismatch: step 2, log 4</td>"));
        assert!(page.contains("3 battles"));
    }

    #[test]
    fn names_and_text_are_escaped() {
        let page = index(&[entry("attack/<x>", "match")]);
        assert!(page.contains("attack/&lt;x&gt;.html"));
        assert!(!page.contains("<x>"));
    }
}
