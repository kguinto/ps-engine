//! Checking one side's choice without playing it ([`check_choice`]), with the same code a
//! step reads choices with, so the two can't disagree.
//!
//! Each decision's module reads the choices before it plays anything: team preview
//! (`start.rs`, with `team_choice.rs`), a turn (`turn_choice.rs`), replacements
//! (`replacements.rs`, with `replacement_choice.rs`), and revivals with Revival Blessing
//! (`revival.rs` and `both_revivals.rs`, with `revival_choice.rs`). Each takes [`Sides`],
//! which says whose choices to read: both, for a step, or one, for a check. A check reads
//! only that side, so it doesn't refuse the choice for the other side's being missing,
//! and runs the decision's reading as the step would, then stops before playing.
//!
//! A step reads the sides in a fixed order and stops at the first refusal, so when both
//! sides' choices are wrong it names one of them. A check of either side alone names its
//! own.

use crate::battle::Battle;
use crate::state::Progress;
use crate::{
    BattleState, Choices, Rolls, SideChoice, SideId, StepError, replacements, start, turn_choice,
};

/// Whether a side's choice is allowed at the battle's current decision, without playing
/// anything: the answer [`step`](crate::step()) would give about it, whatever the other
/// side chooses.
///
/// Like a step, it can refuse a choice as unavailable
/// ([`StepError::UnavailableChoice`]) when the refusal shows the player something their
/// request didn't, such as a foe's Shadow Tag trapping their Pokémon, or a move disabled
/// out of sight. So checking a choice can show the player that, as trying it in a step
/// would, without committing them to anything. The state in the error has it shown, and
/// choosing again from that state keeps it shown, as a step refused the same way does.
/// Checking from the state passed in instead gives the same refusal again.
///
/// It checks the choice only, not whether the engine can play it: a move the engine
/// doesn't support yet passes the check, and the step stops at it with
/// [`StepError::Unported`].
///
/// # Errors
///
/// [`StepError::InvalidChoice`] or [`StepError::UnavailableChoice`] if the choice isn't
/// allowed, as [`step`](crate::step()) would refuse it, including when the side has
/// nothing to choose.
pub fn check_choice(
    state: &BattleState,
    side: SideId,
    choice: &SideChoice,
) -> Result<(), StepError> {
    let mut choices = Choices::none();
    match side {
        SideId::P1 => choices.p1 = Some(choice.clone()),
        SideId::P2 => choices.p2 = Some(choice.clone()),
    }
    // Reading choices makes no rolls and writes nothing to the log or the trace.
    let mut battle = Battle::new(state, Rolls::likeliest(), false);
    let sides = Sides::Only(side);
    match battle.state.progress {
        Progress::NotStarted | Progress::Ended(_) => refuse_any(&battle, &choices, sides),
        Progress::TeamPreview => start::read_teams(&battle, &choices, sides).map(drop),
        Progress::Move => turn_choice::read(&battle, &choices, sides).map(drop),
        Progress::Switch(slots) => replacements::check(&mut battle, slots, &choices, sides),
    }
}

/// Whose choices to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sides {
    /// Both, as a step does: each side that's asked has to choose.
    Both,
    /// One side's alone, to check it.
    Only(SideId),
}

impl Sides {
    /// Whether to read this side's choice.
    pub(crate) fn includes(self, side: SideId) -> bool {
        match self {
            Self::Both => true,
            Self::Only(only) => only == side,
        }
    }

    /// The sides to read, player 1's first.
    pub(crate) fn each(self) -> impl Iterator<Item = SideId> {
        SideId::ALL
            .into_iter()
            .filter(move |&side| self.includes(side))
    }
}

/// Refuses any choice before the battle starts, when nobody has anything to choose, and
/// any step at all once it's over, even with no choices.
pub(crate) fn refuse_any(
    battle: &Battle<'_>,
    choices: &Choices,
    sides: Sides,
) -> Result<(), StepError> {
    if battle.state.ended() {
        return Err(StepError::InvalidChoice(
            "the battle is over, so there's nothing to choose".to_owned(),
        ));
    }
    if sides.each().all(|side| choices.side(side).is_none()) {
        return Ok(());
    }
    Err(StepError::InvalidChoice(
        "the battle hasn't started, so there's nothing to choose".to_owned(),
    ))
}
