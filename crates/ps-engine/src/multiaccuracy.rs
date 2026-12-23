//! Moves that check their accuracy again before each hit after the first, as Triple
//! Axel and Population Bomb do (Showdown's `multiaccuracy`, in `hitStepMoveHitLoop`).
//!
//! A later hit rolls its accuracy as `t1:p1a:tripleaxel:p2a:hit2:accuracy`, and a miss
//! stops the hits without saying so (`attack.rs`). Showdown works it out in floating
//! point, apart from the first hit's check (`hit_steps.rs`): the move's accuracy, times
//! the user's accuracy stage and divided by the target's evasion stage, then the
//! `ModifyAccuracy` effects. The engine works it out as a fraction and rounds it up,
//! which agrees with Showdown below 100 for an accuracy of 90, every such move's, but
//! not for 85 (the test below). So another accuracy stops the battle as unported, and so
//! does an effect such as Wide Lens changing it. Keen Eye's holder, and a move whose data
//! says so, ignore the target's evasion (Showdown's `ignoreEvasion`). No Guard still
//! makes every hit land.

use std::borrow::Cow;

use ps_data::Accuracy;

use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::hit_steps;
use crate::modifier::Modifier;
use crate::moves::Usable;
use crate::{AbilityId, BoostStat, Effect, Moment, PokemonId, Question, RollId, StepError};

/// Whether a move that checks its accuracy for each hit reaches its target again, at
/// hit `number` (`hit_steps.rs`).
pub(crate) fn hits_again(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    number: Option<u8>,
) -> Result<bool, StepError> {
    let target = attack.targets[0];
    let effect = Effect::Move(attack.usable.id).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(attack::moment(
            battle,
            attack.position,
            effect,
            attack.user,
            target,
            number,
        )),
        occurrence: attack.occurrence,
        question: Question::Accuracy,
    };
    roll(battle, attack.usable, attack.user, target, name)
}

/// Whether a move that checks its accuracy for each hit, as Triple Axel does, hits its
/// target again, at hit 2 or later, as Showdown's `hitStepMoveHitLoop`. The user's
/// accuracy and the target's evasion change it apart, by stage, with no rounding: the
/// roll succeeds when it's below the exact result, which is the same as below the result
/// rounded up, for the accuracy such moves have. No Guard still makes it hit. `name`
/// names the roll.
///
/// # Errors
///
/// If the roll can't be made, the move's accuracy isn't 90, or an effect such as Wide
/// Lens would change it.
fn roll(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    name: RollId,
) -> Result<bool, StepError> {
    let Accuracy::Percent(accuracy) = usable.data.accuracy else {
        return Ok(true);
    };
    // Showdown's floating point gives the exact result rounded up only for some
    // accuracies, such as 90, every such move's; not for 85 (`tests` below).
    if accuracy != 90 {
        return Err(StepError::Unported(Cow::Borrowed(
            "an accuracy checked for each hit, other than 90",
        )));
    }
    let noguard = AbilityId::new("noguard").expect("an ability");
    let has_noguard = |id: PokemonId| battle.state.pokemon(id).ability() == noguard;
    if has_noguard(user) || has_noguard(target) {
        return Ok(true);
    }
    // Showdown multiplies effects such as Wide Lens into its floating-point accuracy for
    // a later hit, which the engine doesn't do.
    if hit_steps::modified(battle, usable, user, target)? != Modifier::ONE {
        return Err(StepError::Unported(Cow::Borrowed(
            "an effect changing the accuracy of a later hit",
        )));
    }
    // Keen Eye's `onModifyMove`, or the move's data, sets `ignoreEvasion`.
    let keen_eye = AbilityId::new("keeneye").expect("an ability");
    let evasion = if usable.data.ignore_evasion == Some(true)
        || battle.state.pokemon(user).ability() == keen_eye
    {
        0
    } else {
        battle
            .state
            .pokemon(target)
            .boosts()
            .get(BoostStat::Evasion)
    };
    let (numerator, denominator) = staged_accuracy(
        u32::from(accuracy),
        battle.state.pokemon(user).boosts().get(BoostStat::Accuracy),
        evasion,
    );
    battle
        .dice
        // Above 100 it's certain, and Showdown still rolls.
        .chance(name, numerator.div_ceil(denominator).min(100), 100)
}

/// An accuracy changed by the user's accuracy stage and then the target's evasion stage,
/// each from -6 to 6, as a fraction: Showdown multiplies and divides by `(3 + n) / 3`.
fn staged_accuracy(accuracy: u32, accuracy_stage: i8, evasion_stage: i8) -> (u32, u32) {
    let by = |stage: i8| (3 + u32::from(stage.unsigned_abs().min(6)), 3);
    let (mut numerator, mut denominator) = (accuracy, 1);
    let (up, down) = by(accuracy_stage);
    if accuracy_stage > 0 {
        numerator *= up;
        denominator *= down;
    } else {
        numerator *= down;
        denominator *= up;
    }
    let (up, down) = by(evasion_stage);
    if evasion_stage > 0 {
        numerator *= down;
        denominator *= up;
    } else {
        numerator *= up;
        denominator *= down;
    }
    (numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guard against other accuracies matters only for later data: every move that
    /// checks its accuracy for each hit has 90 in the data now.
    #[test]
    fn every_move_that_checks_accuracy_for_each_hit_has_90() {
        let patch = ps_data::latest();
        let mut found = 0;
        for (id, data) in &patch.moves {
            if data.multiaccuracy == Some(true) {
                assert_eq!(data.accuracy, Accuracy::Percent(90), "{id}");
                found += 1;
            }
        }
        assert!(found >= 2, "Triple Axel and Population Bomb at least");
    }

    /// Showdown works it out in floating point, which the engine doesn't use. Rounded up,
    /// the two agree wherever it matters, below 100, for an accuracy of 90, which is every
    /// move's that checks it for each hit. They don't for 85: 85 × 5/3 ÷ 5/3 comes to
    /// just over 85. Showdown's multipliers are `[1, 4/3, 5/3, 2, 7/3, 8/3, 3]`.
    #[test]
    #[allow(
        clippy::float_arithmetic,
        reason = "checking against Showdown's arithmetic"
    )]
    fn staged_accuracy_rounds_up_as_showdowns_floats_do_below_100() {
        let table = [1.0, 4.0 / 3.0, 5.0 / 3.0, 2.0, 7.0 / 3.0, 8.0 / 3.0, 3.0];
        for accuracy in [90_u32] {
            for a in -6_i8..=6 {
                for e in -6_i8..=6 {
                    let mut showdown = f64::from(accuracy);
                    let at = |stage: i8| table[usize::from(stage.unsigned_abs())];
                    if a > 0 {
                        showdown *= at(a);
                    } else {
                        showdown /= at(a);
                    }
                    if e > 0 {
                        showdown /= at(e);
                    } else if e < 0 {
                        showdown *= at(e);
                    }
                    let (numerator, denominator) = staged_accuracy(accuracy, a, e);
                    let ours = numerator.div_ceil(denominator);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let theirs = showdown.ceil() as u32;
                    if ours < 100 || theirs < 100 {
                        assert_eq!(ours, theirs, "{accuracy} at {a}, {e}");
                    }
                }
            }
        }
    }
}
