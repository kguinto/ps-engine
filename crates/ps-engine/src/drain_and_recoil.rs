//! What an attack's damage costs or gives its user: recoil, Steel Beam's half of its
//! HP, Struggle's quarter (`moves/struggle.rs`), and draining.
//!
//! Showdown's `applyRecoilDamage` takes the HP: for a move with recoil, a share of the
//! damage, rounded to the nearest, halves up, and at least 1, `[from] Recoil`; for Steel
//! Beam (`mindBlownRecoil`), half its user's maximum HP, rounded, from a condition named
//! after the move. It runs once after the last hit with all the damage the hits did
//! (`attack.rs`), or for Struggle after a last hit that did no damage to a target it
//! reached, and also at once for a hit that a substitute took, with what the
//! substitute took (`moves/substitute.rs`). Draining heals by a share of each hit's
//! damage, as Showdown's `heal` for `drain`.

use crate::arithmetic::hp_share_rounded;
use crate::battle::Battle;
use crate::moves::Usable;
use crate::{Arg, ConditionId, Effect, LineKind, MoveId, PokemonId, StepError};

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
    // Showdown's `applyRecoilDamage` checks the move's data directly, not through an
    // event.
    if struggle {
        crate::moves::struggle::recoil(battle, user);
    } else if data.mind_blown_recoil == Some(true) {
        half_hp_recoil(battle, user, usable.id)?;
    } else if let Some((numerator, denominator)) = data.recoil {
        let amount = hp_share_rounded(dealt, numerator, denominator);
        let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
        battle.damage(user, amount, Some((recoil, user)))?;
    }
    Ok(())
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

/// Heals the user of a draining move, as Showdown's `heal` for `drain`: by at least 1,
/// unless the share is 0, and not at full HP.
pub(crate) fn drain(battle: &mut Battle<'_>, user: PokemonId, amount: u32, target: PokemonId) {
    let pokemon = battle.state.pokemon(user);
    let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
    if amount == 0 || hp == 0 || hp >= max {
        return;
    }
    let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
    battle.set_hp(user, healed);
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Hp(battle.hp_info(user)),
        Arg::from_arg(Arg::Text("drain".into())),
        Arg::of(battle.pokemon_arg(target)),
    ];
    battle.add_with_hp(user, LineKind::Heal, args);
}
