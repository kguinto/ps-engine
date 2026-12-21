//! What every web page here needs: text made safe to put in one, and the repo's address to
//! link to.

/// Where the code is, for the pages to link to.
pub const REPO: &str = "https://github.com/kguinto/ps-engine";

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
}
