//! Moving a battle on to its next decision.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use crate::battle::Battle;
use crate::state::Progress;
use crate::{
    BattleState, Choices, LogEntry, Phase, Position, Requests, RollId, RollRecord, Rolls,
    SideChoice, SideId, SlotChoice, TraceEvent, replacements, start, turn,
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
    /// What the engine did, in order: which effects' handlers ran, what changed, the rolls,
    /// the orders and ties, and damage calculations, each placed in the log. See
    /// [`TraceEvent`]. Empty if [`StepOptions::trace`] was off. Unstable until the first
    /// release: it may change between versions, so show it, but don't store it or parse it
    /// for logic.
    pub trace: Vec<TraceEvent>,
}

/// A step that stopped before its next decision: why, and what it did up to there.
///
/// The state passed in is unaffected, though an unavailable choice gives back a new one
/// to choose again from. The log, rolls and trace go as far as the engine got, which is
/// often the place most worth looking at when it stops at something it doesn't support
/// yet. They're for showing, like [`StepOutput::trace`]: a step that stopped can't be
/// carried on from there. A choice refused before anything happened leaves them empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedStep {
    /// Why it stopped.
    pub error: StepError,
    /// What happened before it stopped, as in [`StepOutput::log`].
    pub log: Vec<LogEntry>,
    /// Every roll made before it stopped, in order.
    pub rolls: Vec<RollRecord>,
    /// What the engine did before it stopped, as in [`StepOutput::trace`], placed in this
    /// log and pointing to these rolls. Empty if [`StepOptions::trace`] was off.
    pub trace: Vec<TraceEvent>,
}

impl fmt::Display for StoppedStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for StoppedStep {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Why a step couldn't be taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepError {
    /// A choice that makes no sense, such as a move the Pokémon doesn't have.
    InvalidChoice(String),
    /// A choice that isn't possible right now, such as a disabled move, whose refusal
    /// shows its player something their request didn't. The player chooses again
    /// from the state it holds, whose request shows it. Showdown calls a refusal that
    /// shows nothing new invalid, so the engine does too.
    UnavailableChoice(Box<Unavailable>),
    /// The list of numbers ran out.
    RollsExhausted,
    /// The engine doesn't support something yet, named.
    Unported(Cow<'static, str>),
}

/// An unavailable choice, and what its refusal showed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable {
    /// Why it was refused.
    pub why: String,
    /// The battle at the same decision, with the request showing what the refusal
    /// showed. It stays shown until the next step is taken, so a second refusal, or
    /// asking for the request again, shows it too.
    pub state: BattleState,
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChoice(why) => write!(f, "invalid choice: {why}"),
            Self::UnavailableChoice(refused) => write!(f, "unavailable choice: {}", refused.why),
            Self::RollsExhausted => f.write_str("the list of numbers ran out"),
            Self::Unported(what) => write!(f, "not supported yet: {what}"),
        }
    }
}

impl std::error::Error for StepError {}

/// Moves a battle on to its next decision, or to its end.
///
/// The first step starts the battle and takes no choices: it ends at team preview. The
/// second takes both teams and ends when the players choose their first moves. Each one
/// after that plays a turn with the moves chosen, and ends when the players choose the
/// next turn's, or who replaces Pokémon that fainted, or one that a move such as U-turn
/// switched out partway through the turn, or when the battle is won. A step that takes
/// replacements brings them in and ends at the next turn's choice, after playing the
/// rest of the turn if it stopped partway.
///
/// # Errors
///
/// If a choice isn't allowed, the numbers run out, or the battle needs something
/// the engine doesn't support yet, such as an attack. The error says which, with what
/// the step did before it stopped.
pub fn step(
    state: &BattleState,
    choices: &Choices,
    rolls: Rolls<'_>,
) -> Result<StepOutput, StoppedStep> {
    step_with(state, choices, rolls, StepOptions::default())
}

/// How to take a step, for [`step_with`]. [`step`] takes the default.
///
/// Start from [`StepOptions::default`], so that a new option doesn't break callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StepOptions {
    /// Whether to record [`StepOutput::trace`]. It's on by default. Off, the trace is
    /// left empty and costs little; nothing else changes.
    pub trace: bool,
}

impl StepOptions {
    /// These options, with the trace on or off.
    #[must_use]
    pub const fn with_trace(mut self, trace: bool) -> Self {
        self.trace = trace;
        self
    }
}

impl Default for StepOptions {
    fn default() -> Self {
        Self { trace: true }
    }
}

/// Takes a step as [`step`] does, with options, such as leaving out the trace.
///
/// # Errors
///
/// As [`step`].
pub fn step_with(
    state: &BattleState,
    choices: &Choices,
    rolls: Rolls<'_>,
    options: StepOptions,
) -> Result<StepOutput, StoppedStep> {
    let mut battle = Battle::new(state, rolls, options.trace);
    let played = play(&mut battle, choices).and_then(|()| battle.exit_unchecked());
    // Something unsupported noted where it couldn't be returned (`Battle::stop_later`)
    // wins over a later error, such as running out of numbers, which may have come of
    // carrying on past it.
    if let Err(error) = battle.check_unsupported().and(played) {
        return Err(battle.stop(error));
    }
    // The step ends at a new decision, where nothing has been refused yet.
    battle.state.forget_revealed();
    Ok(battle.finish())
}

fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    match battle.state.progress {
        Progress::NotStarted if !choices.is_none() => Err(StepError::InvalidChoice(
            "the battle hasn't started, so there's nothing to choose".to_owned(),
        )),
        Progress::NotStarted => start::preview(battle),
        Progress::TeamPreview => start::begin(battle, choices),
        Progress::Move => turn::play(battle, choices),
        Progress::Switch(slots) => replacements::play(battle, slots, choices),
        Progress::Ended(_) => Err(StepError::InvalidChoice(
            "the battle is over, so there's nothing to choose".to_owned(),
        )),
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
        Phase::Awaiting(_) => Err(StepError::Unported(Cow::Borrowed("listing choices"))),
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
    /// What the engine did, in order.
    pub trace: Vec<TraceEvent>,
    /// The switch the plan didn't cover, if the turn stopped at one.
    pub unanswered: Option<Requests>,
}

/// Plays a whole turn, answering any switches from the plan.
///
/// # Errors
///
/// As [`step`]. No turn can be played yet, so at the moment it always fails.
pub fn run_turn(state: &BattleState, input: &TurnInput<'_>) -> Result<TurnOutput, StepError> {
    let _ = (state, input);
    Err(StepError::Unported(Cow::Borrowed("playing a whole turn")))
}
