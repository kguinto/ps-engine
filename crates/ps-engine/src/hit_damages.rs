//! The damage one hit of an attack does to each of its targets: Showdown's
//! `getSpreadDamage`, with what its `spreadDamage` and `runMoveEffects` refuse before any
//! is dealt. `one_hit.rs` runs it for each hit, and deals the damage.
//!
//! Each target not behind a substitute is checked again for whether the move can affect
//! it (`hit_immunity.rs`), then its damage is worked out (`damage.rs`), unless the attack
//! has no power against it. A target immune, or revived in its slot and waiting there to
//! switch back in (`Battle::inactive_in_slot`), is left out of the rest of the hit: the
//! waiting one only once its damage is worked out, with its rolls and its effectiveness
//! said, as Showdown's `spreadDamage` refuses a Pokémon that isn't active. A hit that
//! leaves out every target fails, saying so (`-fail`) unless the move has effects on its
//! user or makes its user faint, as Showdown's `runMoveEffects` does.

use std::borrow::Cow;

use crate::attack::Attack;
use crate::battle::Battle;
use crate::damage::{self, Hit};
use crate::hit_immunity;
use crate::moves::AttackHooks;
use crate::{LineKind, StepError, Tag};

/// What the damage calculation gives for each target of a hit.
pub(crate) struct Damages<'a> {
    /// Which targets the hit left out after the calculation, of all of them: those
    /// immune, and those it couldn't hurt for not being active.
    pub left_out: Vec<bool>,
    /// The damage to each target neither behind a substitute nor left out, in order:
    /// `None` for an attack with no power against it.
    pub amounts: Vec<Option<u32>>,
    /// Whether each of those was a critical hit.
    pub crits: Vec<bool>,
    /// Those targets' hits, each with its type effectiveness, if the calculation got that
    /// far.
    pub reached: Vec<Hit<'a>>,
}

/// Checks that the move can still affect each target not behind a substitute, then
/// works out the damage to each that it can: Showdown's `getSpreadDamage`. Gives
/// nothing if the hit affected none of its targets, having said it failed (`-fail`)
/// unless the move has effects on its user (`self`) or makes its user faint, as
/// Showdown's `runMoveEffects` writes nothing for those.
///
/// Showdown's damage calculation checks type immunity first. Every target passed that
/// before the first hit, but a later hit can find one immune, as when Symbiosis has just
/// given it an Air Balloon.
///
/// A Pokémon revived in its slot that waits there to switch back in
/// (`Battle::inactive_in_slot`) can be aimed at, and its damage is worked out, with its
/// rolls and its effectiveness said, but Showdown's `spreadDamage` refuses to hurt a
/// Pokémon that isn't active, so the hit leaves it out of the rest: no damage, no side
/// effects and no reactions. An attack with no power against it isn't refused there,
/// since there's no damage to deal.
pub(crate) fn each<'a>(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    all: &[Hit<'a>],
    behind: &[bool],
    number: Option<u8>,
) -> Result<Option<Damages<'a>>, StepError> {
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    let mut left_out = vec![false; all.len()];
    let mut amounts = Vec::with_capacity(all.len());
    let mut crits = Vec::with_capacity(all.len());
    let mut reached = Vec::with_capacity(all.len());
    let mut waiting = false;
    for ((hit, &behind), left_out) in all.iter().zip(behind).zip(&mut left_out) {
        if behind {
            continue;
        }
        if !hit_immunity::immunity(battle, attack.usable, hit.target, true) {
            *left_out = true;
            continue;
        }
        let powerless = hooks
            .powerless
            .is_some_and(|powerless| powerless(battle, attack.user, hit.target));
        let (amount, crit, steps) = if powerless {
            (None, false, None)
        } else {
            let calculated = damage::damage(battle, hit)?;
            let found = calculated.effectiveness;
            (Some(calculated.amount), calculated.crit, found)
        };
        if amount.is_some() && battle.inactive_in_slot.contains(&hit.target) {
            *left_out = true;
            waiting = true;
            continue;
        }
        amounts.push(amount);
        crits.push(crit);
        reached.push(Hit {
            effectiveness: steps,
            ..*hit
        });
    }
    if !left_out.iter().all(|&left_out| left_out) {
        return Ok(Some(Damages {
            left_out,
            amounts,
            crits,
            reached,
        }));
    }
    // Showdown gives up on the whole attack if its first hit affects none of its targets,
    // which immunity alone can't do then: Showdown's `hitStepTypeImmunity` has just
    // dropped every immune target, and nothing runs between it and the first hit.
    if !waiting && number.is_none_or(|number| number == 1) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a first hit that affects none of its targets",
        )));
    }
    // Showdown's `runMoveEffects` says the move failed, unless it has effects on its user
    // or makes its user faint.
    let data = attack.usable.data;
    if data.self_.is_none() && data.selfdestruct.is_none() {
        let user = battle.pokemon_arg(attack.user);
        battle.add(LineKind::Fail, vec![user]);
        battle.attr_last_move(Tag::Still, None)?;
    }
    Ok(None)
}
