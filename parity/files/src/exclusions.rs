//! `parity/coverage-excluded.toml`: Showdown's code that no Champions battle can reach, or
//! that the maintainer left out for now, so it isn't counted. The file's opening comment has
//! its rules.
//!
//! `cargo xtask parity coverage` passes these to the harness as JSON, and the parity site's
//! data has them too, so a change to their form has to be one that `main`'s site can read.
//! `kind` was the exception: it's required, since the site groups entries by it. `main`'s
//! site, which draws every preview, reads the whole of `coverage.json` or none of it, so the
//! preview of the pull request that added `kind` had its battles but not what the scenarios
//! test, and its comment said so. That happened once, until it was merged. Making `kind`
//! optional to avoid it would have left every later reader to guess a kind.

use serde::{Deserialize, Serialize};

use crate::{Repo, read};

/// Code that isn't counted, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exclusion {
    /// What sort of reason it is.
    pub kind: ExclusionKind,
    /// Why no battle can reach it, or why it's left out although one can.
    pub reason: String,
    /// What would let a battle reach it, such as `item:powerherb`, if ps-data ever had it. A
    /// test in `xtask` checks that it doesn't, and the harness that Showdown knows the name.
    #[serde(default)]
    pub needs: Vec<String>,
    /// Whole effects.
    #[serde(default)]
    pub effects: Vec<String>,
    /// Single blocks of code.
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Answers to a roll's question that no battle can give. Left out when there are none, so
    /// that a site built from an older version can still read the data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outcomes: Vec<ExcludedOutcome>,
}

/// What sort of reason an exclusion has. The file's opening comment says which goes where.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExclusionKind {
    /// A battle can reach it, but the maintainer chose to leave it out for now. The only real
    /// gaps.
    LeftOut,
    /// It's for Showdown's server and tools, not for playing a battle.
    Tools,
    /// Only other formats, rules, mods and generations reach it.
    OtherFormats,
    /// It needs something Champions or ps-data doesn't have, such as a mechanic, a Pokémon, a
    /// move, an item or an ability.
    NotInChampions,
    /// Nothing in a battle can make it happen: a guard that can't fail, or a case the rest of
    /// Showdown rules out.
    CantHappen,
}

impl ExclusionKind {
    /// Every kind, in the order they're shown.
    pub const ALL: [Self; 5] = [
        Self::LeftOut,
        Self::Tools,
        Self::OtherFormats,
        Self::NotInChampions,
        Self::CantHappen,
    ];
}

/// One answer to one of an effect's rolls, as `exercised.json` writes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExcludedOutcome {
    /// The effect, such as `item:focusband`, or `engine` for the battle engine's own rolls.
    pub effect: String,
    /// The question, as a roll's name writes it, such as `turns`.
    pub question: String,
    /// The answer that can't come up.
    pub answer: Answer,
}

/// An answer to a roll's question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    /// Such as whether it hit.
    Yes(bool),
    /// Such as how many turns.
    Number(i64),
    /// Such as which stat, or a position.
    Id(String),
}

impl std::fmt::Display for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Yes(yes) => write!(f, "{yes}"),
            Self::Number(n) => write!(f, "{n}"),
            Self::Id(id) => f.write_str(id),
        }
    }
}

/// One block of an effect's code, or a whole function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    /// The effect, or one of the battle engine's classes, such as `engine:pokemon`.
    pub effect: String,
    /// The function it's in.
    pub callback: String,
    /// Its code, perhaps cut short. `None` for the whole function.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Reads the file.
///
/// # Errors
///
/// If it can't be read, or has something it shouldn't.
pub fn exclusions(repo: &Repo) -> Result<Vec<Exclusion>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        excluded: Vec<Exclusion>,
    }
    let path = repo.excluded();
    let File { excluded } =
        toml::from_str(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(excluded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_can_be_yes_or_no_a_number_or_an_id() {
        let exclusion: Exclusion = toml::from_str(
            r#"
            kind = "cant-happen"
            reason = "No battle can give these."
            outcomes = [
                { effect = "item:focusband", question = "endures", answer = false },
                { effect = "move:outrage", question = "turns", answer = 3 },
                { effect = "engine", question = "stat", answer = "atk" },
            ]
            "#,
        )
        .unwrap();
        let answers: Vec<Answer> = exclusion.outcomes.into_iter().map(|o| o.answer).collect();
        assert_eq!(
            answers,
            [
                Answer::Yes(false),
                Answer::Number(3),
                Answer::Id("atk".to_owned()),
            ]
        );
    }

    #[test]
    fn every_exclusion_needs_a_kind() {
        let without = toml::from_str::<Exclusion>(r#"reason = "x""#).unwrap_err();
        assert!(
            without.to_string().contains("missing field `kind`"),
            "{without}"
        );
        let unknown = toml::from_str::<Exclusion>("kind = \"maybe\"\nreason = \"x\"").unwrap_err();
        assert!(unknown.to_string().contains("unknown variant"), "{unknown}");
        let kinds: Vec<ExclusionKind> = [
            "left-out",
            "tools",
            "other-formats",
            "not-in-champions",
            "cant-happen",
        ]
        .iter()
        .map(|kind| {
            let text = format!("kind = \"{kind}\"\nreason = \"x\"");
            toml::from_str::<Exclusion>(&text).unwrap().kind
        })
        .collect();
        assert_eq!(kinds, ExclusionKind::ALL);
    }

    /// Only an entry a battle can reach is left out for now, and its reason says so.
    #[test]
    fn the_repos_entries_left_out_for_now_say_a_battle_can_reach_them() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let excluded = exclusions(&Repo::at(&root)).unwrap();
        for exclusion in &excluded {
            let left_out = exclusion.kind == ExclusionKind::LeftOut;
            let says = exclusion.reason.contains("a battle can reach");
            assert_eq!(left_out, says, "{}", exclusion.reason);
        }
        assert!(excluded.iter().any(|e| e.kind == ExclusionKind::LeftOut));
    }
}
