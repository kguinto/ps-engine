//! The list that the search box looks in, which goes in the site's top folder.
//! `scripts/search.js` loads it.

use super::Contents;

/// Each battle's name, kind and address, as a script, since a page opened from disk can't
/// fetch data.
pub(super) fn script(contents: &Contents<'_>) -> String {
    let all: Vec<_> = contents
        .battles
        .iter()
        .filter_map(|entry| {
            let address = contents.address(entry, "")?;
            Some([entry.name.clone(), "battle".to_owned(), address])
        })
        .collect();
    let json = serde_json::to_string(&all).expect("names can be written");
    format!("window.PARITY={json};\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tests::entry;

    #[test]
    fn search_has_every_battle() {
        let battles = [entry("attack/a", "match", true)];
        let script = script(&Contents {
            battles: &battles,
            main: None,
        });
        assert_eq!(
            script,
            "window.PARITY=[[\"attack/a\",\"battle\",\"attack/a.html\"]];\n"
        );
    }
}
