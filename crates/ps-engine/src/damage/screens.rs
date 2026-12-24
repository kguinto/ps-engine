//! Reflect and Light Screen in the damage calculation: their `onAnyModifyDamage`, one of
//! the final modifiers (`final_modifiers.rs`). Each is a condition on a side, which
//! Showdown sorts with a Speed of 0, so it comes after every Pokémon's effects at the
//! same priority, or before them under Trick Room, where their speeds are negative.
//! The hook tables are in the moves' files (`moves/reflect.rs`, `moves/lightscreen.rs`).

use std::borrow::Cow;

use ps_data::MoveCategory;

use super::{Hit, Landed};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::ModifierResult;
use crate::trace::Bearer;
use crate::{AbilityId, GameType, StepError};

/// What a screen on `holder`, a side, does to a hit from someone else on that side,
/// against attacks of `category`: Reflect physical ones, Light Screen special ones,
/// unless it's a critical hit. It's ×2732/4096 in doubles and half in singles. Every
/// side's screens are asked (`final_modifiers.rs`), and each checks the target is on its
/// side, as Showdown's does.
///
/// # Errors
///
/// If the user's Infiltrator would get through it, which isn't ported.
pub(crate) fn weaken(
    battle: &Battle<'_>,
    holder: Bearer,
    hit: &Hit<'_>,
    landed: Landed,
    category: MoveCategory,
) -> ModifierResult {
    let on_its_side = holder == Bearer::Side(hit.target.side);
    if !on_its_side || hit.usable.data.category != category || hit.user == hit.target || landed.crit
    {
        return Ok(None);
    }
    let infiltrator = AbilityId::new("infiltrator").expect("an ability");
    if battle.state.pokemon(hit.user).ability() == infiltrator {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Infiltrator through a screen",
        )));
    }
    Ok(Some(match battle.state.game_type() {
        GameType::Doubles => Modifier::of(2732),
        GameType::Singles => Modifier::HALF,
    }))
}
