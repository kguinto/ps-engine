//! What an attack's damage costs or gives its user: recoil, Steel Beam's half of its
//! HP, Struggle's quarter (`moves/struggle.rs`), and draining.
//!
//! Showdown's `applyRecoilDamage` takes the HP: for a move with recoil, a share of the
//! damage, rounded to the nearest, halves up, and at least 1, `[from] Recoil`; for Steel
//! Beam (`mindBlownRecoil`), half its user's maximum HP, rounded, from a condition named
//! after the move. It runs once after the last hit with all the damage the hits did
//! (`attack.rs`), or, from 2026.9.9, for Struggle after a last hit that did no damage to
//! a target it reached, and also at once for a hit that a substitute took, with what the
//! substitute took (`moves/substitute.rs`). Then the `EmergencyExit` event runs for the
//! user (`emergency_exit.rs`). Draining heals by a share of each hit's damage, as
//! Showdown's `heal` for `drain`.
//!
//! The Showdown each patch before 2026.6.17 is checked against has no
//! `applyRecoilDamage`: a hit on a substitute takes only a move's recoil from what it
//! took, Steel Beam's cost comes from its own mark at its first hit, or after the move
//! (`moves/steelbeam.rs`), and Struggle's comes after the hits whatever damage they did,
//! once any hit didn't fail (`moves/struggle.rs`).

use crate::arithmetic::hp_share_rounded;
use crate::battle::Battle;
use crate::moves::Usable;
use crate::moves::steelbeam::COST_AFTER_HITS_FROM;
use crate::{ConditionId, Effect, MoveId, PatchId, PokemonId, StepError, emergency_exit};

/// The first patch whose Showdown takes Steel Beam's and Struggle's recoil at once from a
/// hit on a substitute, as a move's recoil, rather than leaving it to the move's own
/// code.
const SUBSTITUTE_RECOIL_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

/// The cost to an attack's user of `dealt` damage, if the move has one and the damage
/// isn't 0: Showdown's `applyRecoilDamage`. Struggle costs it even for no damage when
/// `reached_for_nothing`: its last hit reached a target and did it no damage, as when
/// Disguise takes the hit.
///
/// # Errors
///
/// If the user's effects return one as it loses HP.
pub(crate) fn recoil(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &Usable,
    dealt: u32,
    reached_for_nothing: bool,
) -> Result<(), StepError> {
    let data = usable.data;
    let struggle = data.struggle_recoil == Some(true);
    if dealt == 0 && !(struggle && reached_for_nothing) {
        return Ok(());
    }
    let before = battle.state.pokemon(user).hp();
    // Showdown's `applyRecoilDamage` checks the move's data directly, not through an
    // event.
    if struggle {
        crate::moves::struggle::recoil(battle, user);
    } else if data.mind_blown_recoil == Some(true) {
        // Before then, it's taken at the first hit (`moves/steelbeam.rs`).
        if battle.state.patch() < COST_AFTER_HITS_FROM {
            return Ok(());
        }
        half_hp_recoil(battle, user, usable.id)?;
    } else if let Some((numerator, denominator)) = data.recoil {
        let amount = hp_share_rounded(dealt, numerator, denominator);
        let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
        battle.damage(user, amount, Some((recoil, user)))?;
    } else {
        // Showdown's `applyRecoilDamage` returns before its `EmergencyExit` event for a
        // move with no recoil.
        return Ok(());
    }
    emergency_exit::after_user_damage(battle, user, before)
}

/// Whether a hit on a substitute costs the attack's user its recoil from what the
/// substitute took: always for a move with recoil, and for Steel Beam and Struggle from
/// [`SUBSTITUTE_RECOIL_FROM`].
pub(crate) fn taken_from_substitute(battle: &Battle<'_>, usable: &Usable) -> bool {
    let data = usable.data;
    let own = data.struggle_recoil == Some(true) || data.mind_blown_recoil == Some(true);
    !own || battle.state.patch() >= SUBSTITUTE_RECOIL_FROM
}

/// Hurts an attack's user by half its maximum HP, rounded, as Steel Beam does. Showdown
/// says it's from a condition named after the move, which doesn't exist, so the log
/// shows the move's id: `[from] steelbeam`.
///
/// # Errors
///
/// If the user's effects return one as it loses HP.
pub(crate) fn half_hp_recoil(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Result<(), StepError> {
    let max = u32::from(battle.state.pokemon(user).stats().hp);
    let cause = ConditionId::new(id.as_str())
        .expect("every move ported with this recoil has its id among the conditions");
    let cause = Effect::Condition(cause);
    battle.damage(user, max.div_ceil(2), Some((cause, user)))?;
    Ok(())
}

/// Heals the user of a draining move, as Showdown's `heal` for `drain`, by `amount`
/// from `target`: `-heal|p1a: Venusaur|120/155|[from] drain|[of] p2a: Garchomp`. Effects
/// are asked first (`try_heal.rs`), even at full HP: Big Root heals more, and the
/// target's Liquid Ooze hurts the user instead.
///
/// # Errors
///
/// If one of those effects returns one.
pub(crate) fn drain(
    battle: &mut Battle<'_>,
    user: PokemonId,
    amount: u32,
    target: PokemonId,
) -> Result<(), StepError> {
    let drain = Effect::Condition(ConditionId::new("drain").expect("a condition"));
    battle.heal(user, amount, (drain, target))?;
    Ok(())
}
