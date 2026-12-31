//! Moves that check their accuracy again before each hit after the first, as Triple
//! Axel and Population Bomb do (Showdown's `multiaccuracy`, in `hitStepMoveHitLoop`).
//!
//! A later hit rolls its accuracy as `t1:p1a:tripleaxel:p2a:hit2:accuracy`, and a miss
//! stops the hits without saying so (`attack.rs`). Showdown works it out in floating
//! point, apart from the first hit's check (`hit_steps.rs`): the move's accuracy, times
//! the user's accuracy stage and divided by the target's evasion stage, then the
//! `ModifyAccuracy` event, then the `Accuracy` event (`accuracy.rs`), whose ties are
//! named after the hit too, as `t1:p1a:tripleaxel:p2a:hit2:accuracy-order`. Its event
//! runner applies the multiplier that effects such as Bright Powder and Wide Lens chain
//! only to a whole number, so it changes the accuracy only when the stages leave it
//! whole, as they do when neither has changed, and then rounds as `modify` always does.
//! The engine works the staged accuracy out as a fraction, applies the multiplier when
//! Showdown would, and rounds the rest up, which agrees with Showdown for an accuracy of
//! 90, every such move's, but not for 85 (the tests below). So another accuracy stops
//! the battle as unported. An effect such as No Guard can make the hit sure in the
//! `Accuracy` event. A move can ignore the target's evasion, as Keen Eye's holder's do
//! (Showdown's `ignoreEvasion`).

use std::borrow::Cow;

use ps_data::Accuracy;

use crate::accuracy;
use crate::arithmetic::Modifier;
use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::modify_boost::{self, Active};
use crate::moves::Usable;
use crate::{BoostStat, Effect, Moment, PokemonId, Question, RollId, StepError};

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
/// target again, at hit 2 or later, as Showdown's `hitStepMoveHitLoop`, with the chance
/// [`chance`] gives. An effect such as No Guard can still make it hit. `name` names the
/// roll, after which the events' ties are named.
///
/// # Errors
///
/// If the roll can't be made, a handler returns an error, ties can't be rolled, or the
/// move's accuracy isn't 90.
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
    // Showdown's floating point gives what `chance` does only for some accuracies, such
    // as 90, every such move's; not for 85 (`tests` below). Champions' only moves that
    // check accuracy for each hit, Triple Axel and Population Bomb, have 90 in every
    // patch's data, so no battle reaches the error.
    if accuracy != 90 {
        return Err(StepError::Unported(Cow::Borrowed(
            "an accuracy checked for each hit, other than 90",
        )));
    }
    let modifier = accuracy::modified(battle, usable, user, target, name)?;
    if accuracy::sure_to_hit(battle, usable.id, user, target, name)? {
        return Ok(true);
    }
    // The stages as everyone's effects make of them, as Unaware ignores them.
    let active = Active { user, target };
    let own = |pokemon| *battle.state.pokemon(pokemon).boosts();
    let accuracy_stage =
        modify_boost::modified(battle, user, own(user), active).get(BoostStat::Accuracy);
    let evasion_stage = if usable.ignores_evasion {
        0
    } else {
        modify_boost::modified(battle, target, own(target), active).get(BoostStat::Evasion)
    };
    let chance = chance(u32::from(accuracy), accuracy_stage, evasion_stage, modifier);
    battle
        .dice
        // Above 100 it's certain, and Showdown still rolls.
        .chance(name, chance.min(100), 100)
}

/// A later hit's chance out of 100, before it's capped at 100, as Showdown works it out
/// in floating point: the accuracy changed by stage (`staged_accuracy`), then, only if
/// that's a whole number, times the `ModifyAccuracy` event's `modifier` with Showdown's
/// `modify`. Showdown's event runner applies the chained modifier only to a whole number,
/// so an accuracy such as 67.5 is left as it is, whatever the effects. The roll succeeds
/// below it, so the chance is it rounded up.
///
/// This is exact for an accuracy of 90, the only one `roll` allows (`tests` below). Where
/// the staged accuracy is a whole number, Showdown's floating point gives exactly it,
/// apart from two pairs of stages, -2 and -4, and 4 and -4, where it comes to just over
/// 126 and 490, so isn't whole. Times the modifier, it stays a whole number below 2^53,
/// so Showdown's `trunc` of the product loses nothing, and the rest of `modify` is the
/// engine's [`Modifier::apply`].
fn chance(accuracy: u32, accuracy_stage: i8, evasion_stage: i8, modifier: Modifier) -> u32 {
    let (numerator, denominator) = staged_accuracy(accuracy, accuracy_stage, evasion_stage);
    let just_over = matches!((accuracy_stage, evasion_stage), (-2 | 4, -4));
    if numerator % denominator == 0 && !just_over {
        modifier.apply(numerator / denominator)
    } else {
        numerator.div_ceil(denominator)
    }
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

    /// Showdown's arithmetic for a later hit's chance, in floating point: the stages,
    /// then the event runner's `modify` by `modifier` in 4096ths if the result is whole,
    /// then the roll's comparison, which comes to rounding up. Showdown's multipliers are
    /// `[1, 4/3, 5/3, 2, 7/3, 8/3, 3]`.
    #[allow(
        clippy::float_arithmetic,
        clippy::float_cmp,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checking against Showdown's arithmetic"
    )]
    fn showdown(accuracy: u32, accuracy_stage: i8, evasion_stage: i8, modifier: u32) -> u32 {
        let table = [1.0, 4.0 / 3.0, 5.0 / 3.0, 2.0, 7.0 / 3.0, 8.0 / 3.0, 3.0];
        let at = |stage: i8| table[usize::from(stage.unsigned_abs())];
        let mut accuracy = f64::from(accuracy);
        if accuracy_stage > 0 {
            accuracy *= at(accuracy_stage);
        } else {
            accuracy /= at(accuracy_stage);
        }
        if evasion_stage > 0 {
            accuracy /= at(evasion_stage);
        } else if evasion_stage < 0 {
            accuracy *= at(evasion_stage);
        }
        // `runEvent` applies the modifier only to a whole number, and `trunc` is `>>> 0`.
        if accuracy == accuracy.floor() {
            let product = (accuracy * f64::from(modifier)).trunc();
            accuracy = ((product + 2047.0) / 4096.0).trunc();
        }
        accuracy.ceil() as u32
    }

    /// The two agree wherever it matters, below 100, for an accuracy of 90, which is every
    /// move's that checks it for each hit, at every pair of stages and every multiplier
    /// effects could chain, from far below Tangled Feet's and Bright Powder's together to
    /// far above Gravity's, Compound Eyes', Wide Lens' and Zoom Lens' together.
    #[test]
    fn chance_matches_showdowns_floats_below_100() {
        for a in -6_i8..=6 {
            for e in -6_i8..=6 {
                for modifier in 1..=4 * 4096 {
                    let ours = chance(90, a, e, Modifier::of(modifier));
                    let theirs = showdown(90, a, e, modifier);
                    if ours < 100 || theirs < 100 {
                        assert_eq!(ours, theirs, "90 at {a}, {e}, times {modifier}");
                    }
                }
            }
        }
    }

    /// Showdown leaves the multiplier out at the two pairs of stages where its floating
    /// point comes to just over a whole number, which only shows once the multiplier is
    /// low enough to bring the accuracy below 100.
    #[test]
    fn the_multiplier_is_left_out_where_floats_come_just_over_a_whole_number() {
        // Halved, 126 would be 63; left out, it rounds up to 127 in Showdown and stays 126
        // in the engine, both certain.
        assert_eq!(chance(90, -2, -4, Modifier::HALF), 126);
        assert_eq!(showdown(90, -2, -4, 2048), 127);
        // Where the stages leave it whole, the multiplier applies: 90 × 0.9 is 81.
        assert_eq!(chance(90, 0, 0, Modifier::of(3686)), 81);
        assert_eq!(showdown(90, 0, 0, 3686), 81);
        // And where they don't, it doesn't: 90 ÷ 4/3 is 67.5, whatever the multiplier.
        assert_eq!(chance(90, -1, 0, Modifier::of(3686)), 68);
        assert_eq!(showdown(90, -1, 0, 3686), 68);
    }

    /// For 85 they don't agree: 85 × 5/3 ÷ 5/3 comes to just over 85.
    #[test]
    fn showdowns_floats_differ_for_85() {
        assert_eq!(chance(85, 2, 2, Modifier::ONE), 85);
        assert_eq!(showdown(85, 2, 2, 4096), 86);
    }
}
