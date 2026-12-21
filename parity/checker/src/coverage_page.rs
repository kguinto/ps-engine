//! The coverage page: every effect with code in Showdown, the scenarios written to test it,
//! the others it runs in, and the code none of them runs. Then what's excluded, and why. It also says how many random
//! battles ran each effect, but that's by chance, so it changes no total and no status.
//!
//! It's one file with nothing loaded from elsewhere, like the views it links to. Each
//! effect's row has its name as its anchor, such as `coverage.html#ability:drizzle`, which
//! is how a battle's page links to the effects it ran. The box and the menu that filter the
//! rows need the page's small script.
//!
//! In CI the data can come from a pull request, and `main` publishes the page. So all text
//! from it is escaped, and a scenario is only a link if the caller knows its page.

use std::fmt::Write;

use crate::exercised::{Coverage, Effect, Exclusion};
use crate::page::{REPO, escape};

/// The page's file name, beside the index.
pub const FILE: &str = "coverage.html";

/// Kinds of effect, as their names start, and as headings.
const KINDS: [(&str, &str); 4] = [
    ("ability", "Abilities"),
    ("item", "Items"),
    ("move", "Moves"),
    ("condition", "Conditions"),
];

/// The page. `address` gives where a scenario's page is, or `None` if it has none.
#[must_use]
pub fn page(coverage: &Coverage, address: &dyn Fn(&str) -> Option<String>) -> String {
    let exercised = &coverage.exercised;
    let (mut totals, mut sections) = (String::new(), String::new());
    for (kind, title) in KINDS {
        let effects: Vec<_> = exercised
            .effects
            .iter()
            .filter(|(name, _)| name.split(':').next() == Some(kind))
            .collect();
        let count =
            |test: &dyn Fn(&Effect) -> bool| effects.iter().filter(|(_, e)| test(e)).count();
        let _ = write!(
            totals,
            "<tr><td>{title}</td><td class=\"n\">{}</td><td class=\"n\">{}</td>\
             <td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td></tr>",
            effects.len(),
            count(&|e| !e.subject_of.is_empty()),
            count(&Effect::in_a_scenario),
            count(&|e| e.blocks_missed() == 0),
            effects
                .iter()
                .map(|(_, e)| e.blocks_missed())
                .sum::<usize>(),
        );
        let _ = write!(
            sections,
            "<section><h2>{title}</h2><table class=\"effects\"><tr><th>Effect</th>\
             <th>Written to test it</th><th>Also runs in</th><th>Code no scenario runs</th><th>Random battles, by chance</th></tr>"
        );
        for (name, effect) in effects {
            row(&mut sections, name, effect, address);
        }
        sections.push_str("</table></section>");
    }
    let commit: String = exercised.showdown.chars().take(7).collect();
    format!(
        "<!DOCTYPE html>
<html lang=\"en\"><head><meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>Parity coverage</title>
<style>{STYLE}</style></head><body>
<p class=\"back\"><a href=\"index.html\">All views</a> · <a href=\"{REPO}\">GitHub</a></p>
<h1>What the scenarios test</h1>
<p class=\"meta\">Which effects' code the scenarios run on Showdown <code>{commit}</code>. It says nothing \
about whether the engine gets them right: effects verified against the engine aren't counted yet. The \
{random} random battles look for problems nobody thought to test, so running in one doesn't count.</p>
<table class=\"totals\"><tr><th></th><th>Effects</th><th>With a scenario written to test them</th><th>In any scenario</th><th>All code run</th>\
<th>Blocks no scenario runs</th></tr>{totals}</table>
<div class=\"bar\"><input id=\"filter\" type=\"search\" placeholder=\"Filter by effect, scenario or code\">
<select id=\"show\"><option value=\"\">Every effect</option><option value=\"none\">In no scenario</option>\
<option value=\"partly\">In a scenario, with code missed</option><option value=\"all\">In a scenario, all code run</option>\
<option value=\"untested\">With no scenario written to test them</option>\
<option value=\"never\">In no battle at all</option></select></div>
{sections}
{excluded}
<script>{SCRIPT}</script>
</body></html>
",
        commit = escape(&commit),
        random = exercised.random_battles,
        excluded = excluded_html(&coverage.excluded),
    )
}

fn row(out: &mut String, name: &str, effect: &Effect, address: &dyn Fn(&str) -> Option<String>) {
    let state = match (effect.in_a_scenario(), effect.blocks_missed()) {
        (false, _) if effect.random == 0 => "none never",
        (false, _) => "none",
        (true, 0) => "all",
        (true, _) => "partly",
    };
    let (tests, others): (Vec<_>, Vec<_>) = effect
        .scenarios
        .iter()
        .partition(|name| effect.subject_of.contains(name));
    let random = match effect.random {
        0 => "—".to_owned(),
        // The file stops counting there.
        20.. => "20 or more".to_owned(),
        n => n.to_string(),
    };
    let id = name.split_once(':').map_or(name, |(_, id)| id);
    let _ = write!(
        out,
        "<tr id=\"{name}\" class=\"{state}{untested}\"><td>{id}</td><td>{tests}</td><td>{others}</td>\
         <td>{missed}</td><td>{random}</td></tr>",
        name = escape(name),
        id = escape(id),
        untested = if tests.is_empty() { " untested" } else { "" },
        tests = scenarios_html(&tests, address),
        others = scenarios_html(&others, address),
        missed = missed_html(effect),
    );
}

/// Scenarios, linked to their pages, and folded away if there are many.
fn scenarios_html(names: &[&String], address: &dyn Fn(&str) -> Option<String>) -> String {
    let links: Vec<_> = names
        .iter()
        .map(|name| match address(name) {
            Some(address) => format!("<a href=\"{}\">{}</a>", escape(&address), escape(name)),
            None => escape(name),
        })
        .collect();
    match links.len() {
        0 => "—".to_owned(),
        1..=3 => links.join("<br>"),
        n => format!(
            "<details><summary>{n} scenarios</summary>{}</details>",
            links.join("<br>")
        ),
    }
}

/// What no scenario runs, folded away unless the whole effect is one short list.
fn missed_html(effect: &Effect) -> String {
    let mut parts = String::new();
    for callback in &effect.not_run {
        let _ = write!(parts, "<p><code>{}</code>: all of it</p>", escape(callback));
    }
    for (callback, blocks) in &effect.missed {
        let _ = write!(parts, "<p><code>{}</code>:</p>", escape(callback));
        for block in blocks {
            let _ = write!(parts, "<pre>{}</pre>", escape(block));
        }
    }
    match effect.blocks_missed() {
        0 => "—".to_owned(),
        1 => format!("<details><summary>1 block</summary>{parts}</details>"),
        n => format!("<details><summary>{n} blocks</summary>{parts}</details>"),
    }
}

fn excluded_html(excluded: &[Exclusion]) -> String {
    if excluded.is_empty() {
        return String::new();
    }
    let mut out = "<h2>Not counted</h2><p class=\"meta\">No Champions battle can reach these. \
                   Code for older generations isn't counted either.</p>"
        .to_owned();
    for exclusion in excluded {
        let count = exclusion.effects.len() + exclusion.blocks.len();
        let _ = write!(
            out,
            "<details><summary>{count}: {}</summary>",
            escape(&exclusion.reason)
        );
        if !exclusion.effects.is_empty() {
            let _ = write!(out, "<p>{}</p>", escape(&exclusion.effects.join(", ")));
        }
        for block in &exclusion.blocks {
            let _ = write!(
                out,
                "<p>{} <code>{}</code>:</p><pre>{}</pre>",
                escape(&block.effect),
                escape(&block.callback),
                escape(&block.code)
            );
        }
        out.push_str("</details>");
    }
    out
}

const STYLE: &str = "
:root{--bg:#fff;--fg:#1d1d1f;--mute:#6e6e73;--line:#e5e5ea;--tag:#f2f2f7;--link:#0a66d8;--bad:#d70015;--good:#248a3d;--mono:ui-monospace,SFMono-Regular,Menlo,monospace}
@media (prefers-color-scheme:dark){:root{--bg:#1c1c1e;--fg:#f2f2f7;--mute:#98989d;--line:#38383a;--tag:#2c2c2e;--link:#64a8ff;--bad:#ff6961;--good:#30d158}}
body{font:14px/1.45 system-ui,sans-serif;background:var(--bg);color:var(--fg);margin:0;padding:20px 24px 80px;max-width:1200px}
h1{font-size:20px;margin:0 0 4px}h2{font-size:16px;margin:24px 0 6px}.back{margin:0 0 8px;font-size:13px}.meta{color:var(--mute);margin:0 0 12px;max-width:80ch}
a{color:var(--link);text-decoration:none}a:hover{text-decoration:underline}code,pre{font-family:var(--mono);font-size:12.5px}
table{border-collapse:collapse}th{text-align:left;color:var(--mute);font-weight:600;font-size:12px}th,td{padding:4px 10px;border-bottom:1px solid var(--line);vertical-align:top}
.totals th:not(:first-child),td.n{text-align:right}
table.effects{width:100%;table-layout:fixed}table.effects th:nth-child(1){width:16%}table.effects th:nth-child(2),table.effects th:nth-child(3){width:22%}table.effects th:nth-child(5){width:12%}
table.effects td{overflow-wrap:anywhere}table.effects td:first-child{font-family:var(--mono);font-size:13px;border-left:3px solid var(--line)}
tr.none td:first-child{border-left-color:var(--bad)}tr.all td:first-child{border-left-color:var(--good)}
tr:target{background:var(--tag)}tr[id]{scroll-margin-top:60px}
.bar{position:sticky;top:0;background:var(--bg);padding:10px 0;margin-top:12px;border-bottom:1px solid var(--line);display:flex;gap:10px;flex-wrap:wrap;z-index:1}
#filter{flex:1;max-width:420px}#filter,#show{padding:6px 10px;font:inherit;border:1px solid var(--line);border-radius:6px;background:var(--bg);color:var(--fg)}
summary{cursor:pointer}details p{margin:6px 0 2px}pre{margin:2px 0 4px;padding:4px 8px;background:var(--tag);border-radius:4px;white-space:pre-wrap;overflow-wrap:anywhere}
";

/// Hides rows that don't match the box and the menu, and tables with none left.
const SCRIPT: &str = "const f=document.getElementById('filter'),w=document.getElementById('show');f.oninput=w.onchange=()=>{const q=f.value.toLowerCase();for(const s of document.querySelectorAll('section')){let any=false;for(const r of s.querySelectorAll('tr[id]')){r.hidden=w.value&&!r.classList.contains(w.value)||q&&!(r.id+r.textContent).toLowerCase().includes(q);any||=!r.hidden}s.hidden=!any}}";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;

    #[test]
    fn each_effect_says_what_runs_it_and_what_nothing_does() {
        let page = page(&coverage(), &|name| {
            (name == "turn/rain").then(|| "https://main.example/turn/rain.html".to_owned())
        });
        // A scenario with no page is only text.
        assert!(
            page.contains(
                "<tr id=\"ability:drizzle\" class=\"partly\"><td>drizzle</td><td>\
             <a href=\"https://main.example/turn/rain.html\">turn/rain</a></td><td>gone/x</td><td><details>"
            ),
            "{page}"
        );
        assert!(page.contains("<code>onEnd</code>:</p><pre>return;</pre>"));
        assert!(page.contains("<tr id=\"item:unused\" class=\"none never untested\">"));
        assert!(page.contains("<code>onTakeItem</code>: all of it"));
        assert!(page.contains("<summary>1: nothing has it</summary><p>ability:airlock</p>"));
        // Effects, written to test them, in a scenario, all code run, blocks.
        assert!(page.contains(
            "<tr><td>Items</td><td class=\"n\">1</td><td class=\"n\">0</td><td class=\"n\">0</td>\
             <td class=\"n\">0</td><td class=\"n\">1</td></tr>"
        ));
    }

    #[test]
    fn no_text_in_the_data_can_add_to_the_page() {
        // A pull request decides what it says, and `main` publishes the page.
        let bad = "\"'><img src=x>";
        let json = serde_json::to_string(&coverage()).unwrap();
        let words = [
            "drizzle",
            "turn/rain",
            "gone/x",
            "onEnd",
            "return;",
            "onTakeItem",
            "unused",
            "abc1234",
            "nothing has it",
            "airlock",
            "move:taunt",
            "onHit",
            "throw;",
        ];
        let text = words.iter().fold(json, |json, word| {
            assert!(json.contains(word), "{word}");
            json.replace(word, &bad.replace('"', "\\\""))
        });
        let page = page(&serde_json::from_str(&text).unwrap(), &|_| None);
        assert!(page.contains("&quot;&#39;&gt;&lt;img src=x&gt;"));
        assert!(!page.contains("<img") && !page.contains("\"'>"));
        // The only link elsewhere is to the repo.
        assert_eq!(page.matches("href=\"http").count(), 1);
    }
}
