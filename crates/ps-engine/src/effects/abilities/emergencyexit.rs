//! Emergency Exit: its holder leaves once its HP falls from above half to half or below.
//!
//! Showdown's `onEmergencyExit`, with no priority, run by the event runner at the
//! places Showdown runs its `EmergencyExit` event, each with the HP its holder had
//! before (`emergency_exit.rs`, which also asks for the switch). It needs its holder to
//! have HP, at most half of it now and more than half before, a Pokémon to bring in,
//! and not to be switched or forced out already. If it passes, its holder is marked to
//! switch out (Showdown's `switchFlag = true`, `self_switch.rs`): `-activate` with the
//! ability.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::emergency_exit::above_half;
use crate::{AbilityId, Arg, Effect, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    emergency_exit: Some(exit),
    ..Hooks::NONE
};

/// Marks the holder to switch out if it has just fallen to half its HP or below from
/// `before`.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn exit(battle: &mut Battle<'_>, holder: PokemonId, before: u16) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(holder);
    let max = pokemon.stats().hp;
    if pokemon.hp() == 0 || above_half(pokemon.hp(), max) || !above_half(before, max) {
        return Ok(());
    }
    let leaving = battle.marked_to_switch(holder) || battle.forced_out(holder);
    if !battle.can_bring_in(holder.side) || leaving {
        return Ok(());
    }
    battle.mark_switching_out(holder, None);
    let ability = AbilityId::new("emergencyexit").expect("Emergency Exit is an ability");
    battle.add_activate(holder, Arg::Effect(Effect::Ability(ability)));
    Ok(())
}
