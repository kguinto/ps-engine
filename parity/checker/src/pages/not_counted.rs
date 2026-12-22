//! "Not counted": what `parity/coverage-excluded.toml` leaves out, and why, at the end of the
//! Effects page and of the battle engine's.
//!
//! Entries are grouped by their `kind`. Code left out for now, which a battle can reach, comes
//! first and open, as the only real gaps; every other kind is folded, with its total. Within a
//! kind there's a row for each reason, the most code first, and its code is grouped by the
//! function or method it's in.
//!
//! Each page has only its own part of each entry. A block belongs to the battle engine if its
//! effect is one of the engine's classes, such as `engine:pokemon`, and an answer if its effect
//! is `engine`; everything else, whole effects included, belongs to the effects. So an entry
//! with both kinds of code is on both pages, each with its own part, and one with none of a
//! page's isn't on it.

use std::fmt::Write;

use parity_files::{Block, ExcludedOutcome, Exclusion, ExclusionKind};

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

/// Styles for the section.
pub(super) const STYLE: &str = include_str!("../styles/not-counted.css");

/// What each kind is called, and what it means, as headings.
fn about(kind: ExclusionKind) -> (&'static str, &'static str) {
    match kind {
        ExclusionKind::LeftOut => (
            "Left out for now",
            "A battle can reach these, but the maintainer chose to leave them out for now. \
             They're the only real gaps here.",
        ),
        ExclusionKind::Tools => (
            "For Showdown's server and tools",
            "Messages, options and code that aren't part of playing a battle.",
        ),
        ExclusionKind::OtherFormats => (
            "Other formats, rules and generations",
            "Only formats, rules, mods and generations that Champions doesn't use reach these.",
        ),
        ExclusionKind::NotInChampions => (
            "Not in Champions or ps-data",
            "Mechanics, Pokémon, moves, items and abilities that Champions or ps-data doesn't \
             have.",
        ),
        ExclusionKind::CantHappen => (
            "Can't happen in a battle",
            "Guards that can't fail, and cases the rest of Showdown already rules out.",
        ),
    }
}

/// One entry's share for a page.
struct Share<'a> {
    reason: &'a str,
    effects: &'a [String],
    blocks: Vec<&'a Block>,
    answers: Vec<ExcludedOutcome>,
}

impl Share<'_> {
    fn count(&self) -> usize {
        self.effects.len() + self.blocks.len() + self.answers.len()
    }
}

/// The section, with one part's share of each entry, or nothing if no entry has any.
pub(super) fn section(excluded: &[Exclusion], part: Part) -> String {
    let shares: Vec<_> = excluded
        .iter()
        .map(|exclusion| {
            let share = Share {
                reason: &exclusion.reason,
                effects: match part {
                    Part::Effects => &exclusion.effects,
                    Part::BattleEngine => &[],
                },
                blocks: exclusion
                    .blocks
                    .iter()
                    .filter(|block| part.has_block(block))
                    .collect(),
                answers: exclusion
                    .outcomes
                    .iter()
                    .filter(|outcome| part.has_outcome(outcome))
                    .cloned()
                    .collect(),
            };
            (exclusion.kind, share)
        })
        .filter(|(_, share)| share.count() > 0)
        .collect();
    if shares.is_empty() {
        return String::new();
    }
    let total: usize = shares.iter().map(|(_, share)| share.count()).sum();
    let mut out = format!(
        "<h2 id=\"not-counted\">Not counted <span class=\"mute\">· {total}</span></h2>\
         <p class=\"mute\">This code doesn't count as missed, because no Champions battle can \
         reach it, apart from what's left out for now. Code for older generations isn't \
         counted or listed either.</p>"
    );
    for kind in ExclusionKind::ALL {
        let mut of_kind: Vec<_> = shares
            .iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, share)| share)
            .collect();
        if of_kind.is_empty() {
            continue;
        }
        // Stable, so reasons with the same count keep the file's order.
        of_kind.sort_by_key(|share| std::cmp::Reverse(share.count()));
        out += &kind_html(kind, &of_kind);
    }
    out
}

/// One kind's reasons, folded unless it's left out for now.
fn kind_html(kind: ExclusionKind, shares: &[&Share<'_>]) -> String {
    let (name, means) = about(kind);
    let count: usize = shares.iter().map(|share| share.count()).sum();
    let (class, open) = match kind {
        ExclusionKind::LeftOut => ("kind left-out", " open"),
        _ => ("kind", ""),
    };
    let mut out = format!(
        "<details class=\"{class}\"{open}><summary><b>{name}</b> <span class=\"mute\">{count} \
         in {}</span></summary><p class=\"mute\">{means}</p><table class=\"list reasons\">",
        if shares.len() == 1 {
            "1 reason".to_owned()
        } else {
            format!("{} reasons", shares.len())
        }
    );
    for share in shares {
        let _ = write!(
            out,
            "<tr><td class=\"r\">{}</td><td><details><summary>{}</summary>",
            share.count(),
            prose(share.reason)
        );
        if !share.effects.is_empty() {
            let _ = write!(
                out,
                "<p class=\"mono\">{}</p>",
                escape(&share.effects.join(", "))
            );
        }
        out += &blocks_html(&share.blocks);
        out += &outcomes::excluded(&share.answers);
        out += "</details></td></tr>";
    }
    out + "</table></details>"
}

/// A reason, escaped, with what's between backticks shown as code.
fn prose(reason: &str) -> String {
    let parts: Vec<_> = reason.split('`').collect();
    let mut out = String::new();
    for (at, part) in parts.iter().enumerate() {
        let closed = at + 1 < parts.len();
        if at % 2 == 1 && closed {
            let _ = write!(out, "<code>{}</code>", escape(part));
        } else if at % 2 == 1 {
            // A backtick with none to close it is only text.
            let _ = write!(out, "`{}", escape(part));
        } else {
            out += &escape(part);
        }
    }
    out
}

/// Blocks grouped by where they are: each function or method once, then its blocks. A class
/// of the battle engine is named without `engine:`, as in `pokemon.heal`.
fn blocks_html(blocks: &[&Block]) -> String {
    let mut places: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for block in blocks {
        // Data from before `code` could be left out has an empty one instead.
        let code = block.code.as_deref().unwrap_or_default();
        match places
            .iter_mut()
            .find(|(effect, callback, _)| *effect == block.effect && *callback == block.callback)
        {
            Some((_, _, codes)) => codes.push(code),
            None => places.push((&block.effect, &block.callback, vec![code])),
        }
    }
    if places.is_empty() {
        return String::new();
    }
    let mut out = "<table class=\"blocks\">".to_owned();
    for (effect, callback, codes) in places {
        let place = match effect.strip_prefix(ENGINE_CLASS) {
            Some(class) => format!("<code>{}.{}</code>", escape(class), escape(callback)),
            None => format!("{} <code>{}</code>", escape(effect), escape(callback)),
        };
        let _ = write!(out, "<tr><td>{place}</td><td>");
        let code: Vec<_> = codes.into_iter().filter(|code| !code.is_empty()).collect();
        if code.is_empty() {
            out += "<span class=\"mute\">all of it</span>";
        }
        for code in code {
            let _ = write!(out, "<pre>{}</pre>", escape(code));
        }
        out += "</td></tr>";
    }
    out + "</table>"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;

    #[test]
    fn each_page_has_its_own_part_of_an_entry() {
        let excluded = coverage().excluded;
        let effects = section(&excluded, Part::Effects);
        assert!(
            effects.contains("Not counted <span class=\"mute\">· 3</span>"),
            "{effects}"
        );
        assert!(effects.contains(
            "<tr><td class=\"r\">1</td><td><details><summary>nothing has it</summary>\
             <p class=\"mono\">ability:airlock</p>"
        ));
        assert!(effects.contains("<summary>no Z-Moves</summary>"));
        assert!(effects.contains("<td>move:taunt <code>onHit</code></td><td><pre>throw;</pre>"));
        assert!(effects.contains(
            "<td>move:curse <code>onEnd</code></td><td><span class=\"mute\">all of it</span>"
        ));
        assert!(!effects.contains("engine") && !effects.contains("turn limit"));

        let engine = section(&excluded, Part::BattleEngine);
        assert!(!engine.contains("nothing has it") && !engine.contains("move:"));
        assert!(
            engine.contains("Not counted <span class=\"mute\">· 4</span>"),
            "{engine}"
        );
        assert!(engine.contains("<td><code>pokemon.getNature</code></td><td><pre>x;</pre>"));
        assert!(engine.contains("<p>engine <code>crit</code>: <code>true</code></p>"));
    }

    #[test]
    fn what_is_left_out_for_now_comes_first_and_open() {
        let engine = section(&coverage().excluded, Part::BattleEngine);
        let at = |text: &str| engine.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(engine.contains(
            "<details class=\"kind left-out\" open><summary><b>Left out for now</b> \
             <span class=\"mute\">2 in 1 reason</span>"
        ));
        assert!(at("Left out for now") < at("Not in Champions or ps-data"));
        assert!(engine.contains(
            "<details class=\"kind\"><summary><b>Not in Champions or ps-data</b> \
             <span class=\"mute\">2 in 1 reason</span>"
        ));
        // A method is named once, with each of its blocks.
        assert!(
            engine.contains("<td><code>battle.tie</code></td><td><pre>a;</pre><pre>b;</pre></td>")
        );
        assert!(engine.contains("the turn limit, in <code>tie</code></summary>"));
    }

    #[test]
    fn a_kinds_reasons_go_from_the_most_code_to_the_least() {
        let mut excluded = coverage().excluded;
        excluded[0].effects.push("ability:x".to_owned());
        excluded[0].effects.push("ability:y".to_owned());
        let effects = section(&excluded, Part::Effects);
        let at = |text: &str| effects.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(at("nothing has it") < at("no Z-Moves"));
        assert!(effects.contains("5 in 2 reasons"));
    }

    #[test]
    fn backticks_show_code() {
        assert_eq!(prose("a `b<` c"), "a <code>b&lt;</code> c");
        assert_eq!(prose("`a` and `b"), "<code>a</code> and `b");
    }

    #[test]
    fn with_nothing_to_show_there_is_no_section() {
        assert_eq!(section(&[], Part::Effects), "");
        let excluded = &coverage().excluded[..1];
        assert_eq!(section(excluded, Part::BattleEngine), "");
    }
}
