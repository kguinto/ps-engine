//! Moving a battle on to its next decision.

use std::collections::BTreeMap;
use std::fmt;

use crate::{
    BattleState, Choices, LogEntry, Phase, Position, Requests, RollId, RollRecord, Rolls,
    SideChoice, SideId, SlotChoice,
};

/// What a step produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepOutput {
    /// The battle at its next decision, or over.
    pub state: BattleState,
    /// What happened. It includes things each player shouldn't see; see
    /// [`LogEntry::Split`].
    pub log: Vec<LogEntry>,
    /// Every roll that was made, in order.
    pub rolls: Vec<RollRecord>,
    /// How many numbers were used from [`Rest::List`](crate::Rest::List).
    pub consumed: usize,
    /// Chosen rolls that didn't come up, or whose value didn't fit.
    pub unused: Vec<RollId>,
}

/// Why a step couldn't be taken. The state passed in is unaffected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepError {
    /// A choice that makes no sense, such as a move the Pokémon doesn't have.
    InvalidChoice(String),
    /// A choice that isn't possible right now, such as a disabled move.
    UnavailableChoice(String),
    /// The list of numbers ran out.
    RollsExhausted,
    /// The engine doesn't support something yet.
    Unported(&'static str),
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChoice(why) => write!(f, "invalid choice: {why}"),
            Self::UnavailableChoice(why) => write!(f, "unavailable choice: {why}"),
            Self::RollsExhausted => f.write_str("the list of numbers ran out"),
            Self::Unported(what) => write!(f, "not supported yet: {what}"),
        }
    }
}

impl std::error::Error for StepError {}

/// Moves a battle on to its next decision, or to its end.
///
/// # Errors
///
/// If a choice isn't allowed, the numbers run out, or the battle needs something
/// the engine doesn't support yet. At the moment that's every battle.
pub fn step(
    state: &BattleState,
    choices: &Choices,
    rolls: Rolls<'_>,
) -> Result<StepOutput, StepError> {
    // Nothing rolls yet.
    let _ = rolls;
    match state.phase() {
        Phase::NotStarted if !choices.is_none() => Err(StepError::InvalidChoice(
            "the battle hasn't started, so there's nothing to choose".to_owned(),
        )),
        Phase::NotStarted => Err(StepError::Unported("battle start")),
        Phase::Awaiting(_) => Err(StepError::Unported("taking a turn")),
        Phase::Ended(_) => Err(StepError::InvalidChoice("the battle is over".to_owned())),
    }
}

/// Everything one side could choose right now. Empty if it has nothing to choose.
///
/// # Errors
///
/// If the engine doesn't support the current decision yet.
pub fn legal_choices(state: &BattleState, side: SideId) -> Result<Vec<SideChoice>, StepError> {
    // Nothing that depends on the side can be reached yet.
    let _ = side;
    match state.phase() {
        Phase::NotStarted | Phase::Ended(_) => Ok(Vec::new()),
        Phase::Awaiting(_) => Err(StepError::Unported("listing choices")),
    }
}

/// What [`run_turn`] needs for a whole turn.
#[derive(Clone, Debug)]
pub struct TurnInput<'a> {
    /// The choices at the start of the turn.
    pub choices: Choices,
    /// Who to switch in if a switch comes up before the next turn.
    pub plan: MidTurnPlan,
    /// The rolls for the whole turn.
    pub rolls: Rolls<'a>,
}

/// Answers to switches that might come up before the next turn.
pub type MidTurnPlan = BTreeMap<(Position, SwitchReason), SlotChoice>;

/// Why a Pokémon has to be switched in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchReason {
    /// The one there is leaving partway through the turn, for example with U-turn.
    MidTurn,
    /// The one there fainted.
    Fainted,
}

/// What a whole turn produced. The fields are as in [`StepOutput`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnOutput {
    /// The battle at the start of the next turn, over, or at a switch the plan
    /// didn't cover.
    pub state: BattleState,
    /// What happened.
    pub log: Vec<LogEntry>,
    /// Every roll that was made, in order.
    pub rolls: Vec<RollRecord>,
    /// How many numbers were used from the list.
    pub consumed: usize,
    /// Chosen rolls that didn't come up, or whose value didn't fit.
    pub unused: Vec<RollId>,
    /// The switch the plan didn't cover, if the turn stopped at one.
    pub unanswered: Option<Requests>,
}

/// Plays a whole turn, answering any switches from the plan.
///
/// # Errors
///
/// As [`step`]. At the moment it always fails.
pub fn run_turn(state: &BattleState, input: &TurnInput<'_>) -> Result<TurnOutput, StepError> {
    let _ = (state, input);
    Err(StepError::Unported("playing a whole turn"))
}
