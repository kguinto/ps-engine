//! What every web page here shares: the frame around it, with the bar of sections, search
//! and styles, and text made safe to put in one.
//!
//! Pages are plain files that work from disk as well as from a website. They load nothing
//! from elsewhere, and only `search.js` from the site itself, when someone first uses the
//! search box. `pages.rs` writes that file.

use std::fmt::Write;

/// Where the code is, for the pages to link to.
pub const REPO: &str = "https://github.com/kguinto/ps-engine";

/// The sections in the bar at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// What differs and what's untested.
    Overview,
    /// Moves, abilities, items and conditions.
    Effects,
    /// Scenarios, and random battles that differ.
    Battles,
}

impl Section {
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Overview, "index.html", "Overview"),
        (Self::Effects, "effects.html", "Effects"),
        (Self::Battles, "battles.html", "Battles"),
    ];
}

/// A page's own parts. Everything but `title` is HTML, already escaped.
pub struct Page<'a> {
    /// What the browser's tab says.
    pub title: &'a str,
    /// The section it's in.
    pub section: Section,
    /// The way back to the top folder: empty, or `../`.
    pub top: &'a str,
    /// What goes under the bar.
    pub body: &'a str,
    /// Styles for this kind of page.
    pub style: &'a str,
    /// The page's script, or nothing.
    pub script: &'a str,
}

impl Page<'_> {
    /// The whole page.
    #[must_use]
    pub fn html(&self) -> String {
        let top = self.top;
        let mut sections = String::new();
        for (section, file, name) in Section::ALL {
            let current = if section == self.section {
                " aria-current=\"page\""
            } else {
                ""
            };
            let _ = write!(sections, "<a href=\"{top}{file}\"{current}>{name}</a>");
        }
        format!(
            "<!DOCTYPE html>
<html lang=\"en\"><head><meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>{title}</title>
<style>{STYLE}{style}</style></head><body>
<header><b>Parity</b><nav aria-label=\"Sections\">{sections}<a href=\"{REPO}\">GitHub</a></nav>
<div class=\"find\"><input id=\"find\" type=\"search\" autocomplete=\"off\" data-top=\"{top}\" \
placeholder=\"Go to an effect or battle\" aria-label=\"Go to an effect or battle\"><div id=\"hits\"></div></div></header>
<main>
{body}
</main>
<script>{SEARCH}{script}</script>
</body></html>
",
            title = escape(self.title),
            body = self.body,
            style = self.style,
            script = self.script,
        )
    }
}

/// The trail at the top of a page, such as `Battles / turn / leftovers`, with the pages
/// before and after it. Every part is HTML; the neighbours are addresses.
#[must_use]
pub fn trail(parts: &[String], previous: Option<&str>, next: Option<&str>) -> String {
    let link = |address: Option<&str>, text: &str| {
        address.map_or_else(String::new, |address| {
            format!("<a href=\"{}\">{text}</a>", escape(address))
        })
    };
    format!(
        "<div class=\"trail\"><span>{}</span><span class=\"next\">{}{}</span></div>",
        parts.join(" / "),
        link(previous, "← Previous"),
        link(next, "Next →")
    )
}

/// How an engine's verdict is shown: a class, which gives its colour and mark, and words.
/// `verdict` starts with `match`, `mismatch` or `unported`.
#[must_use]
pub fn verdict(verdict: &str) -> String {
    let (class, words) = match verdict.split_once(": ") {
        Some(("mismatch", at)) => ("differs", format!("Differs: {at}")),
        Some(("unported", what)) => ("unported", format!("Not ported: {what}")),
        _ if verdict == "match" => ("matches", "Matches".to_owned()),
        _ => ("unported", verdict.to_owned()),
    };
    format!("<span class=\"status {class}\">{}</span>", escape(&words))
}

/// Text made safe to put in a page.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Colours are at least 4.5:1 against their background, in light and dark. A status has a
/// mark as well as a colour.
const STYLE: &str = "
:root{color-scheme:light dark;--bg:#fff;--fg:#1d1d1f;--mute:#5c5c62;--line:#dedee3;--panel:#f3f3f6;--link:#0757bd;--bad:#b3001b;--badbg:#fdeaec;--good:#176c2d;--warn:#8a5200;--mono:ui-monospace,SFMono-Regular,Menlo,monospace}
@media (prefers-color-scheme:dark){:root{--bg:#1c1c1e;--fg:#f2f2f7;--mute:#a5a5ab;--line:#3a3a3d;--panel:#29292c;--link:#7db5ff;--bad:#ff8a80;--badbg:#40201f;--good:#62d685;--warn:#f0b458}}
*{box-sizing:border-box;min-width:0}body{font:15px/1.5 system-ui,sans-serif;background:var(--bg);color:var(--fg);margin:0}
a{color:var(--link);text-decoration:none}a:hover{text-decoration:underline}:focus-visible{outline:2px solid var(--link);outline-offset:2px}
header{display:flex;align-items:center;flex-wrap:wrap;gap:4px 18px;padding:0 24px;border-bottom:1px solid var(--line)}
header nav{display:flex}header nav a{color:var(--mute);padding:13px 11px;border-bottom:2px solid transparent}header nav a:hover{color:var(--fg);text-decoration:none}header nav a[aria-current]{color:var(--fg);font-weight:600;border-color:var(--link)}
input,select,button{font:inherit;color:var(--fg);background:var(--bg);border:1px solid var(--line);border-radius:7px;padding:6px 10px;min-height:36px}button{cursor:pointer}
.find{position:relative;margin-left:auto;flex:0 1 290px}.find input{width:100%}#hits{position:absolute;right:0;top:42px;width:min(400px,calc(100vw - 40px));background:var(--bg);border:1px solid var(--line);border-radius:9px;box-shadow:0 8px 28px #0003;overflow:hidden;z-index:9}#hits:empty{display:none}
#hits a{display:flex;justify-content:space-between;gap:12px;padding:9px 12px;color:var(--fg)}#hits a:hover,#hits a:focus{background:var(--panel);text-decoration:none}#hits span{color:var(--mute);font-size:13px}
main{max-width:1200px;margin:0 auto;padding:20px 24px 90px}
h1{font-size:26px;line-height:1.2;margin:0 0 6px;overflow-wrap:anywhere}h2{font-size:17px;margin:28px 0 8px}p{margin:0 0 10px;max-width:80ch}.mute{color:var(--mute)}
code,pre,.mono{font-family:var(--mono);font-size:13px}pre{margin:4px 0;padding:6px 10px;background:var(--panel);border-radius:6px;white-space:pre-wrap;overflow-wrap:anywhere}
.trail{display:flex;flex-wrap:wrap;gap:4px 16px;font-size:14px;color:var(--mute);margin-bottom:12px}.trail .next{margin-left:auto;display:flex;gap:16px}
.status{font-size:14px}.status::before{display:inline-block;width:1.3em;font-weight:700}.differs{color:var(--bad)}.differs::before{content:'✗'}.turns .differs::before{display:inline-block;width:1.2em}.matches,.all{color:var(--good)}.matches::before,.all::before{content:'✓'}.partly{color:var(--warn)}.partly::before{content:'◐'}.unported,.runs,.none{color:var(--mute)}.unported::before,.none::before{content:'–'}.runs::before{content:'○'}
.chips{display:flex;flex-wrap:wrap;gap:8px;margin:12px 0;align-items:center}.chips button[aria-pressed=true]{background:var(--fg);color:var(--bg);border-color:var(--fg)}
.chips input{flex:0 1 300px}.scroll{overflow-x:auto}table.list .mono,table.list .status{white-space:nowrap}table{border-collapse:collapse}table.list{width:100%}th{text-align:left;color:var(--mute);font-size:13px;font-weight:600}table.list th,table.list td{padding:7px 14px 7px 4px;border-bottom:1px solid var(--line);vertical-align:top}.r{text-align:right}
summary{cursor:pointer}[hidden]{display:none!important}
@media(max-width:700px){.find{flex:1 1 100%;margin:0 0 8px}.wide{display:none}}
";

/// Finds effects and battles by name. The list is loaded when it's first needed.
const SEARCH: &str = "{const f=document.getElementById('find'),h=document.getElementById('hits');let p;const load=()=>p??=new Promise(r=>{const s=document.createElement('script');s.src=f.dataset.top+'search.js';s.onload=s.onerror=r;document.head.append(s)});f.onfocus=load;f.oninput=async()=>{await load();const q=f.value.trim().toLowerCase(),all=window.PARITY||[];h.replaceChildren(...(q?all.filter(([n])=>n.toLowerCase().includes(q)).sort((a,b)=>b[0].toLowerCase().startsWith(q)-a[0].toLowerCase().startsWith(q)).slice(0,10):[]).map(([n,k,to])=>{const a=document.createElement('a'),s=document.createElement('span');a.href=/^https:/.test(to)?to:f.dataset.top+to;a.textContent=n;s.textContent=k;a.append(s);return a}))};f.onkeydown=e=>{if(e.key==='Enter')h.querySelector('a')?.click();if(e.key==='Escape'){f.value='';h.replaceChildren()}}}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cannot_add_to_a_page() {
        assert_eq!(
            escape("|-message|<b>\"x\" & 'y'</b>"),
            "|-message|&lt;b&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/b&gt;"
        );
    }

    #[test]
    fn a_page_marks_its_section_and_loads_nothing_from_elsewhere() {
        let page = Page {
            title: "A <title>",
            section: Section::Battles,
            top: "../",
            body: "<p>body</p>",
            style: "",
            script: "",
        }
        .html();
        assert!(page.starts_with("<!DOCTYPE html>"));
        assert!(page.contains("<title>A &lt;title&gt;</title>"));
        assert!(page.contains("<a href=\"../battles.html\" aria-current=\"page\">Battles</a>"));
        assert_eq!(page.matches("aria-current=\"page\"").count(), 1);
        assert!(!page.contains(" src=") && !page.contains("<link"));
        assert_eq!(
            page.matches("http").count(),
            1 + SEARCH.matches("http").count()
        );
    }

    #[test]
    fn each_verdict_has_its_own_look() {
        assert!(verdict("match").contains("\"status matches\">Matches<"));
        assert!(verdict("mismatch: step 2, log 4").contains("differs\">Differs: step 2, log 4<"));
        assert!(verdict("unported: battle start").contains("unported\">Not ported: battle start<"));
        assert!(verdict("<b>").contains("&lt;b&gt;"));
    }
}
