//! What the checker says about a scenario: whether the engine matched Showdown, and if not,
//! why.
//!
//! A [`Verdict`] is kept as data until someone reads it, so a page can link to the line that
//! differs, and CI can sort battles by what differs, without looking for it in text. All of a
//! verdict's text is made here, as its first line ([`Verdict::headline`]) and the rest
//! ([`Verdict::detail`]).
//!
//! `parity/status.json` keeps only the first line. [`Kind::read`] is the one place that reads
//! that back. The file stays as text because CI reads the base branch's copy with a pull
//! request's code, so another form couldn't be compared with the one before it.
//!
//! In CI, a verdict can come from a pull request's own code, as part of a view. So its step or
//! line may not exist, and its text has to be escaped like any other.

use std::fmt;

use ps_engine::SideId;
use serde::{Deserialize, Serialize};

use crate::recording::Roll;

/// How a scenario went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Verdict {
    /// Everything is the same.
    Match,
    /// The engine did something wrong.
    Mismatch(Mismatch),
    /// The engine stopped at something it doesn't support yet, named here.
    Unported(String),
}

/// The kinds of verdict, in the order they're listed: what needs looking at comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// [`Verdict::Mismatch`].
    Mismatch,
    /// [`Verdict::Unported`].
    Unported,
    /// [`Verdict::Match`].
    Match,
}

/// Why a scenario doesn't match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Mismatch {
    /// Both sides have something to compare, and it isn't the same.
    Difference(Difference),
    /// The engine went wrong in a way that leaves nothing to compare.
    Failure(Failure),
}

/// The first thing that differs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difference {
    /// Where it is.
    pub place: Place,
    /// What Showdown has.
    pub showdown: Value,
    /// What the engine has.
    pub engine: Value,
    /// Lines of the log that came just before, the same on both sides.
    pub before: Vec<String>,
}

/// Where a difference is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    /// In a Pokémon, before the battle starts.
    Setup {
        /// Whose it is.
        side: SideId,
        /// Its place in the team, from 1.
        pokemon: usize,
        /// The path into its snapshot, such as `/stats/spe`.
        path: String,
    },
    /// In a step.
    Step {
        /// Which one, from 0.
        index: usize,
        /// Where in it.
        part: Part,
    },
}

/// The parts of a step, and where in each.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Part {
    /// A random number it used, or what for, by its place in the step's rolls, from 1.
    Roll(usize),
    /// A speed tie, by its name.
    Tie(String),
    /// A line of the step's log, from 1.
    Line(usize),
    /// What the players were asked, by its path.
    Requests(String),
    /// The state, by its path.
    State(String),
    /// A choice Showdown refused before the step's own, by its place in the list, from 1.
    Refusal(usize),
    /// What the player was asked after a refused choice, by the choice's place in the
    /// list, from 1, and the path into the request.
    RefusalRequest(usize, String),
}

/// What one side has where they differ.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Value {
    /// Nothing: only the other side has something there.
    Nothing,
    /// A roll.
    Roll(Roll),
    /// A line of the log, some JSON, or whether there's a tie.
    Text(String),
}

/// What went wrong when there's nothing to compare, such as the engine refusing a scenario or
/// a choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    /// The step it was in, from 0, or `None` before the battle or after its last step.
    pub step: Option<usize>,
    /// What went wrong.
    pub why: String,
}

impl Verdict {
    /// Which kind it is.
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self {
            Self::Match => Kind::Match,
            Self::Mismatch(_) => Kind::Mismatch,
            Self::Unported(_) => Kind::Unported,
        }
    }

    /// Its first line, which says what kind it is: `match`, `mismatch: step 2, log 4` or
    /// `unported: battle start`. [`Kind::read`] reads it back.
    #[must_use]
    pub fn headline(&self) -> String {
        first_line(&self.to_string()).to_owned()
    }

    /// The rest of it, such as what each side has, if there's any more.
    #[must_use]
    pub fn detail(&self) -> Option<String> {
        let text = self.to_string();
        text.split_once('\n').map(|(_, rest)| rest.to_owned())
    }
}

impl Kind {
    /// All of them, in order.
    pub const ALL: [Self; 3] = [Self::Mismatch, Self::Unported, Self::Match];

    /// Its name, which a verdict's text starts with.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Mismatch => "mismatch",
            Self::Unported => "unported",
            Self::Match => "match",
        }
    }

    /// Reads a [`Verdict::headline`]: its kind, and what follows it. That's empty for a match,
    /// and for a kind's name alone, which counts of battles use. `None` if it isn't one.
    #[must_use]
    pub fn read(headline: &str) -> Option<(Self, &str)> {
        let (name, rest) = headline.split_once(": ").unwrap_or((headline, ""));
        let kind = Self::ALL.into_iter().find(|kind| kind.name() == name)?;
        Some((kind, rest))
    }
}

impl Mismatch {
    /// Its first line, without what kind of verdict it is: `step 2, log 4`.
    #[must_use]
    pub fn headline(&self) -> String {
        first_line(&self.to_string()).to_owned()
    }
}

fn first_line(text: &str) -> &str {
    text.split('\n').next().unwrap_or_default()
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.kind().name();
        match self {
            Self::Match => f.write_str(name),
            Self::Mismatch(mismatch) => write!(f, "{name}: {mismatch}"),
            Self::Unported(what) => write!(f, "{name}: {what}"),
        }
    }
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Difference(difference) => difference.fmt(f),
            Self::Failure(failure) => failure.fmt(f),
        }
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.place)?;
        for line in &self.before {
            writeln!(f, "              {line}")?;
        }
        writeln!(f, "    showdown: {}", self.showdown)?;
        write!(f, "    engine:   {}", self.engine)
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup {
                side,
                pokemon,
                path,
            } => write!(f, "setup, {side}'s Pokémon {pokemon} {path}"),
            Self::Step { index, part } => write!(f, "step {index}, {part}"),
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Roll(number) => write!(f, "rolls {number}"),
            Self::Tie(name) => write!(f, "ties {name}"),
            Self::Line(number) => write!(f, "log {number}"),
            Self::Requests(path) => write!(f, "requests {path}"),
            Self::State(path) => write!(f, "state {path}"),
            Self::Refusal(number) => write!(f, "refused choice {number}"),
            Self::RefusalRequest(number, path) => {
                write!(f, "the request after refused choice {number} {path}")
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing => f.write_str("(nothing)"),
            Self::Roll(Roll(possible, number)) => write!(f, "1 of {possible}, from {number}"),
            Self::Text(text) => f.write_str(text),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(step) = self.step {
            write!(f, "step {step}: ")?;
        }
        f.write_str(&self.why)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The engine doesn't support `what`.
    pub(crate) fn unported(what: &str) -> Verdict {
        Verdict::Unported(what.to_owned())
    }

    /// A step's log differs at a line, where the sides have these.
    pub(crate) fn line_differs(index: usize, line: usize, showdown: &str, engine: &str) -> Verdict {
        Verdict::Mismatch(Mismatch::Difference(Difference {
            place: Place::Step {
                index,
                part: Part::Line(line),
            },
            showdown: Value::Text(showdown.to_owned()),
            engine: Value::Text(engine.to_owned()),
            before: vec!["|move|p1a: Garchomp|Earthquake|p2a: Arcanine".to_owned()],
        }))
    }

    /// The engine failed in a step, or outside one.
    pub(crate) fn failed(step: Option<usize>, why: &str) -> Verdict {
        Verdict::Mismatch(Mismatch::Failure(Failure {
            step,
            why: why.to_owned(),
        }))
    }

    /// One of each kind of verdict, and of each place a difference can be.
    fn every_verdict() -> Vec<(Verdict, &'static str)> {
        let differs = |place, showdown| {
            Verdict::Mismatch(Mismatch::Difference(Difference {
                place,
                showdown,
                engine: Value::Nothing,
                before: vec![],
            }))
        };
        let step = |part| Place::Step { index: 2, part };
        let text = || Value::Text("3".to_owned());
        let setup = Place::Setup {
            side: SideId::P2,
            pokemon: 1,
            path: "/stats/spe".to_owned(),
        };
        vec![
            (Verdict::Match, "match"),
            (unported("battle start"), "unported: battle start"),
            (line_differs(2, 4, "a", "b"), "mismatch: step 2, log 4"),
            (
                differs(step(Part::Roll(3)), Value::Roll(Roll(16, 9))),
                "mismatch: step 2, rolls 3",
            ),
            (
                differs(step(Part::Tie("t1:start:move-order".to_owned())), text()),
                "mismatch: step 2, ties t1:start:move-order",
            ),
            (
                differs(step(Part::Requests("/p2/side".to_owned())), text()),
                "mismatch: step 2, requests /p2/side",
            ),
            (
                differs(step(Part::State("/turn".to_owned())), text()),
                "mismatch: step 2, state /turn",
            ),
            (
                differs(setup, text()),
                "mismatch: setup, p2's Pokémon 1 /stats/spe",
            ),
            (failed(Some(2), "it broke"), "mismatch: step 2: it broke"),
            (failed(None, "refused\nbadly"), "mismatch: refused"),
        ]
    }

    #[test]
    fn a_headline_is_read_back_as_the_same_kind() {
        for (verdict, headline) in every_verdict() {
            assert_eq!(verdict.headline(), headline);
            let (kind, rest) = Kind::read(headline).unwrap();
            assert_eq!(kind, verdict.kind());
            let expected = match &verdict {
                Verdict::Match => String::new(),
                Verdict::Mismatch(mismatch) => mismatch.headline(),
                Verdict::Unported(what) => what.clone(),
            };
            assert_eq!(rest, expected);
        }
        assert_eq!(Kind::read("mismatch"), Some((Kind::Mismatch, "")));
        assert_eq!(Kind::read("matches"), None);
        assert_eq!(Kind::read(""), None);
    }

    #[test]
    fn a_verdict_is_read_and_written_the_same() {
        for (verdict, _) in every_verdict() {
            let json = serde_json::to_string(&verdict).unwrap();
            assert_eq!(serde_json::from_str::<Verdict>(&json).unwrap(), verdict);
        }
    }

    #[test]
    fn a_difference_is_shown_with_what_came_before() {
        let verdict = line_differs(
            2,
            7,
            "|-crit|p2a: Arcanine",
            "|-damage|p2a: Arcanine|60/197",
        );
        assert_eq!(
            verdict.detail().unwrap(),
            "              |move|p1a: Garchomp|Earthquake|p2a: Arcanine\n    \
             showdown: |-crit|p2a: Arcanine\n    \
             engine:   |-damage|p2a: Arcanine|60/197"
        );
        assert_eq!(Verdict::Match.detail(), None);
    }

    #[test]
    fn rolls_and_gaps_are_shown_in_words() {
        assert_eq!(Value::Roll(Roll(16, 9)).to_string(), "1 of 16, from 9");
        assert_eq!(Value::Nothing.to_string(), "(nothing)");
    }
}
