//! Moves that do something of their own before any move is used in the turn, such as
//! Chilly Reception: Showdown's `priorityChargeCallback` and its `priorityChargeMove`
//! action.
//!
//! When choices are made, Showdown gives each such move an action of its own, which goes
//! after switches and Mega Evolutions and before every move, fastest first by Speed then,
//! with ties settled by `t3:start:charge-order`. Like Mega Evolutions, these actions aren't
//! sorted again between them, since Showdown only sorts the queue again before a move.
//! Each runs the move's charge hook (`moves.rs`) if its user is still on the field and
//! hasn't fainted, then checks for waiting effects (`Update`), as after any action.
//!
//! What the hook does is up to the move: Chilly Reception's only marks its user, so its
//! message can come before it's used (`moves/chillyreception.rs`), and Focus Punch's
//! starts a condition that says so at once (`moves/focuspunch.rs`), as Beak Blast's does
//! (`moves/beakblast.rs`). Shell Trap has one too, but isn't ported.

use crate::battle::Battle;
use crate::moves::{self, Charge};
use crate::speed::{Precedence, Ranked};
use crate::use_move::{Chosen, MoveAction};
use crate::{Effect, PokemonId, Position, Question, StepError, speed};

/// The moves with a charge hook, with their users, in the order their hooks run, as
/// Showdown sorts its queue when choices are made: fastest first, with ties settled by
/// the roll `t3:start:charge-order`.
pub(crate) fn order(
    battle: &mut Battle<'_>,
    actions: &[MoveAction],
) -> Result<Vec<(PokemonId, Charge)>, StepError> {
    let charges: Vec<_> = actions
        .iter()
        .filter_map(|action| {
            let Chosen::Move(id) = action.id else {
                return None;
            };
            let charge = moves::charge(id)?;
            Some((action.user, charge))
        })
        .collect();
    if charges.is_empty() {
        return Ok(Vec::new());
    }
    let name = battle.count_moment(Question::ChargeOrder);
    let keyed = actions
        .iter()
        .filter(|action| charges.iter().any(|(user, _)| *user == action.user))
        .map(|action| {
            let speed = speed::action_speed(battle, action.user)?;
            let ranked = Ranked::new(Precedence::speed(speed), position(battle, action.user));
            Ok(match action.id {
                Chosen::Move(id) => ranked.of(Effect::Move(id)),
                Chosen::Recharge => ranked,
            })
        })
        .collect::<Result<_, StepError>>()?;
    let order = battle.speed_sort(keyed, name)?;
    Ok(order
        .into_iter()
        .map(|place| {
            *charges
                .iter()
                .find(|(user, _)| battle.state.position(*user) == Some(place))
                .expect("each in the order has a charge")
        })
        .collect())
}

/// Runs a move's charge hook for its user, if the user is still on the field and hasn't
/// fainted, then checks for waiting effects.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    user: PokemonId,
    charge: Charge,
) -> Result<(), StepError> {
    if battle.state.position(user).is_none() || battle.fainted(user) {
        return Ok(());
    }
    charge(battle, user);
    battle.check_waiting()
}

fn position(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("everyone with a move to come is on the field")
}
