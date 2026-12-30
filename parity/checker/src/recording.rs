//! Scenarios and recordings, as the harness writes them.
//!
//! The types match those in `parity/harness/src/scenario.ts`. Both sides refuse fields they
//! don't know, so the two can't drift apart unnoticed.

use std::collections::BTreeMap;
use std::fmt;

use ps_engine::{GameType, PokemonSet, RegulationId, RollId, RollValue, SideId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A battle to play: everything that decides what happens in it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// What it's for.
    pub about: String,
    /// The effects it's written to test, such as `item:leftovers`. Others can run in it
    /// too. The harness checks that these do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<String>,
    /// Text that has to be in the log. The harness checks this when recording.
    pub expect: Vec<String>,
    /// The regulation it's played under.
    pub regulation: RegulationId,
    /// How many Pokémon each side has on the field at once. Left out for doubles.
    #[serde(default, skip_serializing_if = "is_doubles")]
    pub game_type: GameType,
    /// The game patch, or `None` for the newest.
    pub patch: Option<ps_engine::PatchId>,
    /// The seed for Showdown's random numbers.
    pub seed: String,
    /// Player 1, then player 2.
    pub players: [Player; 2],
    /// What both sides choose at each decision.
    pub choices: Vec<Choices>,
}

/// Whether a scenario is doubles, which its file leaves out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_doubles(game_type: &GameType) -> bool {
    *game_type == GameType::Doubles
}

/// A player and their team.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Player {
    /// Their name.
    pub name: String,
    /// Their team.
    pub team: Vec<PokemonSet>,
}

/// What both sides choose at one decision, in Showdown's syntax.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choices {
    /// Player 1's choice, if they were asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p1: Option<String>,
    /// Player 2's choice, if they were asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p2: Option<String>,
    /// Choices Showdown refuses, tried in order before these. After the battle ends, one last
    /// step can have only these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<OneSidedChoice>,
}

/// One side's choice, in Showdown's syntax, that it refuses. The harness makes sure only one
/// side has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OneSidedChoice {
    /// Player 1's choice, if it's theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p1: Option<String>,
    /// Player 2's choice, if it's theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p2: Option<String>,
}

/// A choice Showdown refused, and what it said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    /// Whose choice it was.
    pub side: SideId,
    /// The choice, in Showdown's syntax.
    pub choice: String,
    /// Whether it could never work, or can't right now.
    pub kind: RefusalKind,
    /// What Showdown told the player. Not compared: it's only for players.
    pub error: String,
    /// What the player was asked afterwards.
    pub request: serde_json::Value,
}

/// Showdown's split between choices that are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalKind {
    /// It could never work, such as a move the Pokémon doesn't have.
    Invalid,
    /// It can't work right now, such as a move that's disabled.
    Unavailable,
}

impl fmt::Display for RefusalKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid",
            Self::Unavailable => "unavailable",
        })
    }
}

/// What happened when Showdown played a scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recording {
    /// The Showdown commit.
    pub showdown: String,
    /// The SHA-256 of the scenario's file.
    pub scenario: String,
    /// The battle before anything has happened.
    pub setup: Snapshot,
    /// What happened at each decision. The first has no choices: it starts the battle. A
    /// last one, after the battle is over, can have only refused choices.
    pub steps: Vec<Step>,
    /// The winner's name, empty for a tie, or `None` if the battle isn't over.
    pub winner: Option<String>,
}

/// What happened at one decision.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// What the players chose.
    pub choices: Choices,
    /// Every number Showdown drew.
    pub numbers: Vec<u32>,
    /// The rolls the engine makes too.
    pub rolls: Vec<Roll>,
    /// Speed ties and random targets.
    pub named: BTreeMap<RollId, RollValue>,
    /// Ties the engine has no name for, because they shouldn't matter.
    pub unnamed: Vec<UnnamedTie>,
    /// The raw log, with both halves of lines that players see differently.
    pub log: Vec<String>,
    /// What each side was asked next.
    pub requests: Requests,
    /// The state afterwards.
    pub state: Snapshot,
    /// The choices refused before this step's, or between its two sides' choices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<Refusal>,
}

/// A roll: how many results were possible, and the number drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roll(pub u32, pub u32);

/// A tie that has no name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnnamedTie {
    /// The Showdown event it happened in.
    pub event: String,
    /// What was tied, in the order Showdown settled on.
    pub order: Vec<String>,
}

/// What each side was asked, as Showdown's JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requests {
    /// Player 1's.
    pub p1: Value,
    /// Player 2's.
    pub p2: Value,
}

/// Effects and how many turns they have left, or `None` if they don't run out.
pub type Timed = BTreeMap<String, Option<u32>>;

/// The parts of a battle's state that are compared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// The turn.
    pub turn: u32,
    /// The weather.
    pub weather: Timed,
    /// The terrain.
    pub terrain: Timed,
    /// Other effects on the whole field, such as Trick Room.
    pub field: Timed,
    /// Player 1's side, then player 2's.
    pub sides: [SideSnapshot; 2],
    /// The number each effect's state was given as it started.
    pub orders: EffectOrders,
}

/// Effects by Showdown's id, with the number each one's state was given as it started.
pub type Ordered = BTreeMap<String, u32>;

/// When each effect state in a battle was made: Showdown's `effectOrder`, from the
/// battle's one count, or 0 where Showdown doesn't number it. Laid out as [`Snapshot`] is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectOrders {
    /// The weather's state, which is there even when there's no weather.
    pub weather: u32,
    /// The terrain's state, which is there even when there's no terrain.
    pub terrain: u32,
    /// Other effects on the whole field.
    pub field: Ordered,
    /// Player 1's side, then player 2's.
    pub sides: [SideOrders; 2],
}

/// One side of [`EffectOrders`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideOrders {
    /// Effects on the side.
    pub conditions: Ordered,
    /// Effects on each slot.
    pub slots: Vec<Ordered>,
    /// Its Pokémon, by place in the team. `None` for those that weren't brought.
    pub pokemon: Vec<Option<PokemonOrders>>,
}

/// One Pokémon in [`EffectOrders`]. Its status, ability and item always have a state,
/// even when it has no status or item.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PokemonOrders {
    /// Its status's state.
    pub status: u32,
    /// Its ability's state.
    pub ability: u32,
    /// Its item's state.
    pub item: u32,
    /// The states of the conditions on it.
    pub volatiles: Ordered,
}

/// One side of a [`Snapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideSnapshot {
    /// Effects on the side, such as Reflect and Spikes.
    pub conditions: BTreeMap<String, SideCondition>,
    /// Effects on each slot, such as Wish.
    pub slots: Vec<Timed>,
    /// Its Pokémon, by place in the team. `None` for those that weren't brought.
    pub pokemon: Vec<Option<PokemonSnapshot>>,
}

/// An effect on a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideCondition {
    /// How many turns it has left, if it runs out.
    pub duration: Option<u32>,
    /// How many times it has been used, for hazards.
    pub layers: Option<u32>,
}

/// One Pokémon in a [`Snapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PokemonSnapshot {
    /// Its species and forme.
    pub species: String,
    /// Where it is on the field, if it is.
    pub position: Option<String>,
    /// HP left.
    pub hp: u16,
    /// Maximum HP.
    pub maxhp: u16,
    /// Its status condition.
    pub status: Option<String>,
    /// Its item.
    pub item: Option<String>,
    /// Its ability.
    pub ability: String,
    /// Its types.
    pub types: Vec<String>,
    /// Its stats other than HP, before anything in battle changes them.
    pub stats: BTreeMap<String, u16>,
    /// The stats that have been raised or lowered.
    pub boosts: BTreeMap<String, i8>,
    /// The speed Showdown last recorded for it. Trick Room makes it negative.
    pub speed: i32,
    /// Conditions on it, such as Substitute.
    pub volatiles: Timed,
    /// Each move, its PP and its maximum PP.
    pub moves: Vec<(String, u8, u8)>,
    /// Who Illusion disguises it as: that Pokémon's place in its team as entered, from 0,
    /// as [`SideSnapshot::pokemon`] numbers them. Left out when it isn't disguised, so
    /// recordings without a disguise read and write as they did before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub illusion: Option<u8>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A short battle between two Garchomp and Arcanine, recorded on Showdown.
    pub fn example() -> (Scenario, Recording) {
        let read = |text| serde_json::from_str::<Value>(text).unwrap();
        let scenario = read(include_str!("../tests/example/scenario.json"));
        let recording = read(include_str!("../tests/example/recording.json"));
        (
            serde_json::from_value(scenario).unwrap(),
            serde_json::from_value(recording).unwrap(),
        )
    }

    #[test]
    fn a_recording_is_read_and_written_the_same() {
        let text = include_str!("../tests/example/recording.json");
        let recording: Recording = serde_json::from_str(text).unwrap();
        assert_eq!(
            serde_json::to_value(&recording).unwrap(),
            serde_json::from_str::<Value>(text).unwrap()
        );
    }

    #[test]
    fn unknown_fields_are_refused() {
        let text = include_str!("../tests/example/recording.json");
        let mut recording: Value = serde_json::from_str(text).unwrap();
        recording["steps"][0]["extra"] = Value::Null;
        assert!(serde_json::from_value::<Recording>(recording).is_err());
    }
}
