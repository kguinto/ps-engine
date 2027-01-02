//! Sticky Web: sets a web on the foes' side, which lowers the Speed of each Pokémon on
//! the ground that comes onto it, for good.
//!
//! It's a condition on the side, which fails if the side already has it. It's aimed at
//! the foes' side (`targets.rs`), so it can't miss, and a substitute doesn't stop it.
//!
//! A Pokémon that comes onto the side and is on the ground (`grounded.rs`) gets an
//! `-activate` line naming the web, then its Speed drops by 1, as Showdown's
//! `onSwitchIn`. The drop is caused by the Pokémon on the left of the other side, even
//! one that has fainted (Showdown's `side.foe.active[0]`), through the move, so it's a
//! foe's drop to Defiant and Competitive, and Mirror Armor turns it back on that Pokémon
//! if it has HP left (`stat_changes.rs`). It acts with the other effects of Pokémon
//! coming in (`switch_in.rs`). Showdown keeps Heavy-Duty Boots' holder out of its way
//! too, but Champions has no Heavy-Duty Boots.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, SideCondition, StickyWeb};
use crate::grounded::Grounded;
use crate::moves::HitOutcome;
use crate::{
    Arg, BoostStat, Effect, LineKind, MoveId, PokemonId, Position, Slot, StepError, Visibility,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let web = SideCondition::StickyWeb(StickyWeb {});
        Ok(HitOutcome::from(battle.start_side_condition_saying(
            target.side,
            web,
            None,
        )))
    },
};

/// What the condition does beyond acting on Pokémon coming in: nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Lowers the Speed of a Pokémon on the ground coming onto the side.
///
/// # Errors
///
/// If something that reacts to the drop is unported, or a roll can't be made.
pub(crate) fn switch_in(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    if battle.grounded(pokemon) != Grounded::Yes {
        return Ok(());
    }
    let web = Effect::Move(MoveId::new("stickyweb").expect("a move"));
    let args = vec![battle.pokemon_arg(pokemon), Arg::KindedEffect(web)];
    battle.add(LineKind::Activate, args);
    let source = battle.state.at(Position::new(pokemon.side.foe(), Slot::A));
    battle.boost(pokemon, &[(BoostStat::Spe, -1)], source, web, false)?;
    Ok(())
}
