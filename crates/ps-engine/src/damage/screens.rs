//! Reflect and Light Screen in the damage calculation: the last of the final modifiers
//! (`final_modifiers.rs`), as Showdown sorts a side condition's `onAnyModifyDamage` with a Speed
//! of 0, after every Pokémon's effects.

use std::borrow::Cow;

use ps_data::MoveCategory;

use super::Hit;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{LightScreen, Reflect};
use crate::{AbilityId, Effect, GameType, MoveId, StepError};

/// What a screen on the target's side does to a hit from someone else, as Reflect's and
/// Light Screen's `onAnyModifyDamage`: Reflect against a physical attack, Light Screen
/// against a special one, unless it's a critical hit. It's ×2732/4096 in doubles and
/// half in singles.
///
/// # Errors
///
/// If the user's Infiltrator would get through it, which isn't ported.
pub(super) fn screen(
    battle: &Battle<'_>,
    hit: &Hit<'_>,
    crit: bool,
) -> Result<Option<(Modifier, Effect)>, StepError> {
    let side = battle.state.side(hit.target.side).conditions();
    let screen = match hit.usable.data.category {
        MoveCategory::Physical => side.get::<Reflect>().map(|_| "reflect"),
        MoveCategory::Special => side.get::<LightScreen>().map(|_| "lightscreen"),
        MoveCategory::Status => None,
    };
    let Some(screen) = screen.filter(|_| hit.user != hit.target && !crit) else {
        return Ok(None);
    };
    let infiltrator = AbilityId::new("infiltrator").expect("an ability");
    if battle.state.pokemon(hit.user).ability() == infiltrator {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Infiltrator through a screen",
        )));
    }
    let change = match battle.state.game_type() {
        GameType::Doubles => Modifier::of(2732),
        GameType::Singles => Modifier::HALF,
    };
    Ok(Some((
        change,
        Effect::Move(MoveId::new(screen).expect("a move")),
    )))
}
