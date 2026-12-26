//! The four coverage levels every effect goes through: listed, has a scenario, ported,
//! verified. They're shown as totals over all effects, as the columns of the list, and on
//! each effect's page.
//! The battle engine's page has a strip of its own, counted in methods and with three levels
//! (listed, run by a scenario, verified; there's no list of which methods the engine has, so
//! no ported), drawn by [`strip`] too.
//!
//! Ported is what the engine says of each effect (`ps_engine::effects_with_code`): an effect
//! that needs nothing yet in the battles it can play (quiet) counts as ported, and so does one
//! that Showdown has no code for, such as a move that only its data describes. Verified comes
//! from `verified.json` (`verified.rs`). In data from before either was counted, it's
//! shown as not counted, rather than as none.

use std::fmt::Write;

use crate::exercised::Effect;
use crate::frame::escape;
use ps_engine::Porting;

use crate::coverage::Coverage;

/// One of the four coverage levels, from listed to verified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CoverageLevel {
    Listed,
    HasScenario,
    Ported,
    Verified,
}

impl CoverageLevel {
    pub(super) const ALL: [Self; 4] = [
        Self::Listed,
        Self::HasScenario,
        Self::Ported,
        Self::Verified,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Listed => "Listed",
            Self::HasScenario => "Has a scenario",
            Self::Ported => "Ported",
            Self::Verified => "Verified",
        }
    }

    fn means(self) -> &'static str {
        match self {
            Self::Listed => "it's in ps-data, or Showdown has code for it",
            Self::HasScenario => "one is written to test it",
            Self::Ported => "the engine has it",
            Self::Verified => "scenarios the engine matches test all of it",
        }
    }

    /// Whether an effect has got there, or `None` if that isn't counted yet.
    pub(super) fn reached(self, coverage: &Coverage, name: &str, effect: &Effect) -> Option<bool> {
        let verified = &coverage.verified;
        match self {
            Self::Listed => Some(true),
            Self::HasScenario => Some(!effect.subject_of.is_empty()),
            Self::Ported => (!coverage.ported.is_empty()).then(|| coverage.is_ported(name)),
            Self::Verified => verified.is_measured().then(|| verified.effect(name)),
        }
    }

    /// The list, showing only effects that have got there.
    fn address(self) -> &'static str {
        match self {
            Self::Listed => "effects.html",
            Self::HasScenario => "effects.html?is=tested",
            Self::Ported => "effects.html?is=ported",
            Self::Verified => "effects.html?is=verified",
        }
    }
}

pub(super) const STYLE: &str = ".levels{display:grid;grid-template-columns:repeat(var(--n,4),minmax(0,1fr));gap:8px;margin:16px 0;padding:0;list-style:none}.levels li{border-top:4px solid var(--line);padding-top:7px;color:var(--mute);font-size:14px}.levels li.on{border-color:var(--good);color:var(--fg)}.levels b{display:block}.levels strong{display:block;font-size:24px;line-height:1.3;color:var(--fg)}.levels .share{display:block;height:4px;margin-top:-11px;margin-bottom:7px;background:var(--good)}@media(max-width:600px){.levels{grid-template-columns:repeat(2,minmax(0,1fr))}}";

/// One level of a strip of totals.
pub(super) struct Total<'a> {
    /// Such as `Listed`.
    pub(super) name: &'a str,
    /// How many have got there, or `None` if that isn't counted yet.
    pub(super) count: Option<usize>,
    /// Out of how many.
    pub(super) of: usize,
    /// What getting there means.
    pub(super) means: &'a str,
    /// A page showing those that have got there, if there is one.
    pub(super) address: Option<&'a str>,
}

/// A strip of levels, each with how many have got there and a bar for its share.
pub(super) fn strip(label: &str, totals: &[Total<'_>]) -> String {
    let mut out = format!(
        "<ol class=\"levels\" style=\"--n:{}\" aria-label=\"{}\">",
        totals.len(),
        escape(label)
    );
    for total in totals {
        let (count, share) = match total.count {
            Some(count) if total.of > 0 => (count.to_string(), count * 1000 / total.of),
            _ => ("–".to_owned(), 0),
        };
        let name = total.address.map_or_else(
            || total.name.to_owned(),
            |address| format!("<a href=\"{address}\">{}</a>", total.name),
        );
        let _ = write!(
            out,
            "<li><span class=\"share\" style=\"width:{}.{}%\"></span><b>{name}</b><strong>{count}</strong>{}</li>",
            share / 10,
            share % 10,
            if count == "–" {
                "not counted yet"
            } else {
                total.means
            }
        );
    }
    out + "</ol>"
}

/// How many effects have got to each level, linked to the list, for a page in the top folder.
pub(super) fn totals(coverage: &Coverage) -> String {
    let effects = &coverage.exercised.effects;
    let totals: Vec<_> = CoverageLevel::ALL
        .into_iter()
        .map(|level| {
            // An effect that isn't counted makes the whole level uncounted.
            let reached: Option<Vec<bool>> = effects
                .iter()
                .map(|(name, e)| level.reached(coverage, name, e))
                .collect();
            // A level that isn't counted has nothing to show.
            let address = reached.as_ref().map(|_| level.address());
            Total {
                name: level.name(),
                count: reached.map(|reached| reached.iter().filter(|on| **on).count()),
                of: effects.len(),
                means: level.means(),
                address,
            }
        })
        .collect();
    strip("How far the effects have got", &totals)
}

/// How far one effect has got, for its own page.
pub(super) fn of_one(coverage: &Coverage, name: &str, effect: &Effect) -> String {
    let mut out = "<ol class=\"levels\">".to_owned();
    let tested_by_a_match = coverage
        .verified
        .effects
        .get(name)
        .is_some_and(|e| !e.subject_of.is_empty());
    for level in CoverageLevel::ALL {
        let on = level.reached(coverage, name, effect);
        let what = match (level, on) {
            (_, None) => "not counted yet",
            (CoverageLevel::HasScenario, Some(false)) if effect.in_a_scenario() => {
                "it runs in one, but none tests it"
            }
            (CoverageLevel::HasScenario, Some(false)) => "it runs in none",
            (CoverageLevel::Ported, Some(true))
                if coverage.ported.get(name) == Some(&Porting::Quiet) =>
            {
                "it needs nothing yet in the battles the engine can play"
            }
            (CoverageLevel::Ported, Some(true)) if !coverage.ported.contains_key(name) => {
                "Showdown has no code of its own for it, so there's nothing to port"
            }
            (CoverageLevel::Ported, Some(false)) => "a battle that reaches it stops",
            (CoverageLevel::Verified, Some(false)) if tested_by_a_match => {
                "a scenario the engine matches tests it, but they miss some of it"
            }
            (CoverageLevel::Verified, Some(false)) if !effect.subject_of.is_empty() => {
                "the engine matches no scenario that tests it"
            }
            (level, _) => level.means(),
        };
        let _ = write!(
            out,
            "<li{}><b>{}{}</b>{what}</li>",
            if on == Some(true) {
                " class=\"on\""
            } else {
                ""
            },
            if on == Some(true) { "✓ " } else { "" },
            level.name()
        );
    }
    out + "</ol>"
}

/// Whether an effect has got to a level, as a cell of the list.
pub(super) fn cell(
    level: CoverageLevel,
    coverage: &Coverage,
    name: &str,
    effect: &Effect,
) -> String {
    let words = match (level, level.reached(coverage, name, effect)) {
        (CoverageLevel::HasScenario, Some(true)) if effect.missed_anything() => {
            let what = if effect.blocks_missed() > 0 {
                "code missed"
            } else {
                "outcomes missed"
            };
            return format!("<td><span class=\"status partly\">{what}</span></td>");
        }
        (CoverageLevel::Ported, Some(true))
            if coverage.ported.get(name) == Some(&Porting::Quiet) =>
        {
            return "<td><span class=\"status all\">quiet</span></td>".to_owned();
        }
        (_, Some(true)) => {
            return "<td><span class=\"status all\"><span class=\"unseen\">yes</span></span></td>"
                .to_owned();
        }
        (CoverageLevel::HasScenario, _) if effect.in_a_scenario() => "only runs in one",
        (_, Some(false)) => "–",
        (_, None) => "<span title=\"not counted yet\">–</span>",
    };
    format!("<td class=\"mute\">{words}</td>")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::tests::coverage;

    #[test]
    fn totals_say_what_is_not_counted_rather_than_none() {
        let totals = totals(&coverage());
        assert!(totals.contains("Listed</a></b><strong>2</strong>"));
        assert!(totals.contains("width:50.0%\"></span><b><a href=\"effects.html?is=tested\">"));
        assert!(totals.contains("Has a scenario</a></b><strong>1</strong>"));
        assert!(totals.contains("Ported</a></b><strong>2</strong>"));
        assert!(totals.contains("Verified</a></b><strong>0</strong>"));
        let mut old = coverage();
        old.verified = crate::verified::Verified::default();
        old.ported.clear();
        let totals = super::totals(&old);
        assert!(totals.contains("<b>Verified</b><strong>–</strong>not counted yet"));
        assert!(totals.contains("<b>Ported</b><strong>–</strong>not counted yet"));
    }

    #[test]
    fn an_effect_page_says_why_it_is_not_verified() {
        let mut verified = coverage();
        let drizzle = &verified.exercised.effects["ability:drizzle"].clone();
        assert!(of_one(&verified, "ability:drizzle", drizzle).contains("they miss some of it"));
        let mut partly = verified.clone();
        verified
            .verified
            .effects
            .get_mut("ability:drizzle")
            .unwrap()
            .missed
            .clear();
        assert!(of_one(&verified, "ability:drizzle", drizzle).contains("✓ Verified"));
        let cell = cell(
            CoverageLevel::Verified,
            &verified,
            "ability:drizzle",
            drizzle,
        );
        assert!(cell.contains("status all"));
        partly.verified.effects.clear();
        assert!(of_one(&partly, "ability:drizzle", drizzle).contains("matches no scenario"));
    }

    #[test]
    fn ported_counts_quiet_effects_too() {
        let coverage = coverage();
        let unused = &coverage.exercised.effects["item:unused"];
        assert!(cell(CoverageLevel::Ported, &coverage, "item:unused", unused).contains("quiet"));
        assert!(of_one(&coverage, "item:unused", unused).contains("needs nothing yet"));
        let mut unported = coverage.clone();
        unported
            .ported
            .insert("item:unused".to_owned(), Porting::Unported);
        assert!(
            of_one(&unported, "item:unused", unused).contains("a battle that reaches it stops")
        );
    }

    #[test]
    fn an_effect_that_only_runs_has_no_scenario() {
        let mut effect = Effect {
            scenarios: vec!["turn/a".to_owned()],
            ..Effect::default()
        };
        let none = Coverage::default();
        let cell = |effect: &Effect| cell(CoverageLevel::HasScenario, &none, "item:a", effect);
        let of_one = |effect: &Effect| of_one(&none, "item:a", effect);
        assert!(cell(&effect).contains("only runs in one"));
        assert!(of_one(&effect).contains("it runs in one, but none tests it"));
        effect.subject_of = effect.scenarios.clone();
        assert!(cell(&effect).contains("status all"));
        effect.not_run = vec!["onHit".to_owned()];
        assert!(cell(&effect).contains("code missed"));
        assert!(of_one(&effect).contains("✓ Has a scenario"));
    }
}
