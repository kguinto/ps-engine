//! "Not counted": what `parity/coverage-excluded.toml` leaves out, and why, at the end of the
//! Effects page and of the battle engine's.
//!
//! Each page has only its own part of each entry. A block belongs to the battle engine if its
//! effect is one of the engine's classes, such as `engine:pokemon`, and an answer if its effect
//! is `engine`; everything else, whole effects included, belongs to the effects. So an entry
//! with both kinds of code is on both pages, each with its own part, and one with none of a
//! page's isn't on it.

use std::fmt::Write;

use parity_files::{Block, ExcludedOutcome, Exclusion};

use super::outcomes;
use crate::frame::escape;

/// What a block's effect starts with when it's in the battle engine.
const ENGINE_CLASS: &str = "engine:";

/// What an excluded answer's effect is when it's to one of the battle engine's own rolls.
const ENGINE_ROLLS: &str = "engine";

/// The page an entry's part is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Abilities, items, moves and conditions.
    Effects,
    /// Showdown's battle engine.
    BattleEngine,
}

impl Part {
    fn has_block(self, block: &Block) -> bool {
        block.effect.starts_with(ENGINE_CLASS) == (self == Self::BattleEngine)
    }

    fn has_outcome(self, outcome: &ExcludedOutcome) -> bool {
        (outcome.effect == ENGINE_ROLLS) == (self == Self::BattleEngine)
    }
}

/// The section, with one part's share of each entry, or nothing if no entry has any.
pub(super) fn section(excluded: &[Exclusion], part: Part) -> String {
    let mut entries = String::new();
    for exclusion in excluded {
        let effects: &[String] = match part {
            Part::Effects => &exclusion.effects,
            Part::BattleEngine => &[],
        };
        let blocks: Vec<_> = exclusion
            .blocks
            .iter()
            .filter(|block| part.has_block(block))
            .collect();
        let answers: Vec<_> = exclusion
            .outcomes
            .iter()
            .filter(|outcome| part.has_outcome(outcome))
            .cloned()
            .collect();
        let count = effects.len() + blocks.len() + answers.len();
        if count == 0 {
            continue;
        }
        let _ = write!(
            entries,
            "<details><summary>{count}: {}</summary>",
            escape(&exclusion.reason)
        );
        if !effects.is_empty() {
            let _ = write!(entries, "<p>{}</p>", escape(&effects.join(", ")));
        }
        for block in blocks {
            let (effect, callback) = (escape(&block.effect), escape(&block.callback));
            // Data from before `code` could be left out has an empty one instead.
            let code = block.code.as_deref().unwrap_or_default();
            let _ = if code.is_empty() {
                write!(
                    entries,
                    "<p>{effect} <code>{callback}</code>: all of it</p>"
                )
            } else {
                let code = escape(code);
                write!(
                    entries,
                    "<p>{effect} <code>{callback}</code>:</p><pre>{code}</pre>"
                )
            };
        }
        entries += &outcomes::excluded(&answers);
        entries += "</details>";
    }
    if entries.is_empty() {
        return String::new();
    }
    "<h2 id=\"not-counted\">Not counted</h2><p class=\"mute\">No Champions battle can reach \
     these, unless the reason says so. Code for older generations isn't counted either.</p>"
        .to_owned()
        + &entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;

    #[test]
    fn each_page_has_its_own_part_of_an_entry() {
        let excluded = coverage().excluded;
        let effects = section(&excluded, Part::Effects);
        assert!(effects.contains("<summary>1: nothing has it</summary><p>ability:airlock</p>"));
        assert!(effects.contains("<summary>2: no Z-Moves</summary>"));
        assert!(effects.contains("<p>move:taunt <code>onHit</code>:</p><pre>throw;</pre>"));
        assert!(effects.contains("<p>move:curse <code>onEnd</code>: all of it</p>"));
        assert!(!effects.contains("engine"), "{effects}");

        let engine = section(&excluded, Part::BattleEngine);
        assert!(!engine.contains("nothing has it") && !engine.contains("move:"));
        assert!(
            engine.contains("<summary>2: no Z-Moves</summary>"),
            "{engine}"
        );
        assert!(engine.contains("<p>engine:pokemon <code>getNature</code>:</p><pre>x;</pre>"));
        assert!(engine.contains("<p>engine <code>crit</code>: <code>true</code></p>"));
    }

    #[test]
    fn with_nothing_to_show_there_is_no_section() {
        assert_eq!(section(&[], Part::Effects), "");
        let excluded = &coverage().excluded[..1];
        assert_eq!(section(excluded, Part::BattleEngine), "");
    }
}
