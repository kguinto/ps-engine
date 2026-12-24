//! The status page: `status.md`, which `cargo xtask parity check --write` makes, as a web
//! page. On `main`'s site it comes from the CI run being published, since the file isn't
//! kept in the repo.
//!
//! It draws only what `report.rs` and the files it calls on write: headings, paragraphs,
//! tables, and in their text code, bold and links. Anything else shows as the text it is.
//! The file is data, not trusted to be HTML, so every character is escaped except the one
//! entity the page uses, `&emsp;`, and a link is only made to an `https://` address.

use std::fmt::Write;

use crate::frame::{Page, Section, escape};

/// The page, from the text of `status.md`.
pub(super) fn page(markdown: &str) -> String {
    Page {
        title: "Parity status",
        section: Section::Overview,
        top: "",
        body: &body(markdown),
        style: STYLE,
        script: "",
    }
    .html()
}

const STYLE: &str = "main table{margin:0 0 18px}main th,main td{text-align:left;padding:3px 14px 3px 0;border-bottom:1px solid var(--line);vertical-align:top}";

/// The page's body: each run of lines up to a blank one is a heading, a table or a
/// paragraph.
fn body(markdown: &str) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = markdown.lines().collect();
    for block in lines.split(|line| line.trim().is_empty()) {
        let block: Vec<&str> = block
            .iter()
            .copied()
            .filter(|line| !line.starts_with("<!--"))
            .collect();
        let Some(first) = block.first() else {
            continue;
        };
        if let Some((level, text)) = heading(first) {
            let _ = write!(out, "<h{level}>{}</h{level}>", inline(text));
            let rest = &block[1..];
            if rest.first().is_some_and(|line| line.starts_with('|')) {
                table(&mut out, rest);
            } else if !rest.is_empty() {
                paragraph(&mut out, rest);
            }
        } else if first.starts_with('|') {
            table(&mut out, &block);
        } else {
            paragraph(&mut out, &block);
        }
    }
    out
}

/// A heading's level, from 1 to 4, and its text.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|b| *b == b'#').count();
    let text = line[level..].strip_prefix(' ')?;
    (1..=4).contains(&level).then_some((level, text))
}

fn paragraph(out: &mut String, lines: &[&str]) {
    let _ = write!(out, "<p>{}</p>", inline(&lines.join(" ")));
}

/// A table whose first row is its heading. The row of dashes under it is left out.
fn table(out: &mut String, rows: &[&str]) {
    out.push_str("<table>");
    for (i, row) in rows.iter().enumerate() {
        let cells: Vec<&str> = row
            .trim()
            .trim_start_matches('|')
            .trim_end_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells
            .iter()
            .all(|cell| !cell.is_empty() && cell.bytes().all(|b| b == b'-'))
        {
            continue;
        }
        let tag = if i == 0 { "th" } else { "td" };
        out.push_str("<tr>");
        for cell in cells {
            let _ = write!(out, "<{tag}>{}</{tag}>", inline(cell));
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
}

/// Text with its code, bold and links drawn, and everything else escaped.
fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut bold = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("&emsp;") {
            out.push_str("&emsp;");
            rest = after;
        } else if let Some((code, after)) = rest
            .strip_prefix('`')
            .and_then(|after| after.split_once('`'))
        {
            let _ = write!(out, "<code>{}</code>", escape(code));
            rest = after;
        } else if let Some(after) = rest.strip_prefix("**") {
            out.push_str(if bold { "</b>" } else { "<b>" });
            bold = !bold;
            rest = after;
        } else if let Some((words, address, after)) = link(rest) {
            let _ = write!(out, "<a href=\"{}\">{}</a>", escape(address), inline(words));
            rest = after;
        } else {
            out.push_str(&escape(&c.to_string()));
            rest = &rest[c.len_utf8()..];
        }
    }
    if bold {
        out.push_str("</b>");
    }
    out
}

/// A link at the start of `text`, to an `https://` address: its words, its address and
/// what follows it.
fn link(text: &str) -> Option<(&str, &str, &str)> {
    let (words, after) = text.strip_prefix('[')?.split_once("](")?;
    let (address, after) = after.split_once(')')?;
    let plain = address.starts_with("https://")
        && !address.contains(|c: char| c.is_whitespace() || c == '"' || c == '<');
    (plain && !words.contains('[')).then_some((words, address, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_tables_and_paragraphs_are_drawn() {
        let body = body(
            "<!-- Written by a test. -->\n\n# Parity\n\n[See it](https://example.com/x).\n\n\
             | | |\n|---|---|\n| &emsp;in `turn/` | **1** of 2 |\n\n## More\n\nSome\ntext.\n",
        );
        assert_eq!(
            body,
            "<h1>Parity</h1><p><a href=\"https://example.com/x\">See it</a>.</p>\
             <table><tr><th></th><th></th></tr><tr><td>&emsp;in <code>turn/</code></td>\
             <td><b>1</b> of 2</td></tr></table><h2>More</h2><p>Some text.</p>"
        );
    }

    #[test]
    fn a_page_with_several_tables_draws_each() {
        let body = body(
            "| A |\n|---|\n| 1 |\n\n| B | C |\n|---|---|\n| 2 | 3 |\n\nText.\n\n| D |\n| 4 |\n",
        );
        assert_eq!(
            body,
            "<table><tr><th>A</th></tr><tr><td>1</td></tr></table>\
             <table><tr><th>B</th><th>C</th></tr><tr><td>2</td><td>3</td></tr></table>\
             <p>Text.</p><table><tr><th>D</th></tr><tr><td>4</td></tr></table>"
        );
    }

    #[test]
    fn a_heading_with_no_blank_line_after_it_still_starts_what_follows() {
        assert_eq!(
            body("## Counts\nSome\ntext.\n"),
            "<h2>Counts</h2><p>Some text.</p>"
        );
        assert_eq!(
            body("## Counts\n| A |\n|---|\n| 1 |\n"),
            "<h2>Counts</h2><table><tr><th>A</th></tr><tr><td>1</td></tr></table>"
        );
    }

    #[test]
    fn nothing_in_the_file_can_add_to_the_page() {
        let body = body(
            "# <script>x</script>\n\n[a](javascript:alert(1)) [b](https://x\"onclick=\"y) \
             `<i>` &amp; **<b>\n",
        );
        assert!(!body.contains("<script") && !body.contains("<i>"), "{body}");
        assert!(!body.contains("href=\"javascript") && !body.contains("\"onclick"));
        assert!(body.contains("&amp;amp;"), "{body}");
        // An unclosed bold is closed, so it doesn't run on into the rest of the page.
        assert!(body.ends_with("&lt;b&gt;</b></p>"), "{body}");
    }
}
