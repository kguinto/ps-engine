//! The list that the search box looks in, which goes in the site's top folder.
//! `scripts/search.js` loads it.

use super::{Contents, effect_file};

/// Each effect's and battle's name, kind and address, as a script, since a page opened from
/// disk can't fetch data.
pub(super) fn script(contents: &Contents<'_>) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;
    use crate::pages::tests::entry;
    use crate::verdict::Verdict;

    #[test]
    fn search_has_every_effect_and_battle() {
        let coverage = coverage();
        let battles = [entry("attack/a", Verdict::Match, true)];
        let script = script(&Contents {
            battles: &battles,
            coverage: Some(&coverage),
            main: None,
        });
        assert!(script.starts_with("window.PARITY=[["));
        assert!(script.contains("[\"Drizzle\",\"ability\",\"effects/ability-drizzle.html\"]"));
        assert!(script.contains("[\"attack/a\",\"battle\",\"attack/a.html\"]"));
    }
}
