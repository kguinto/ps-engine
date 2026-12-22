//! What abilities and items do, as far as the engine has them, and which it hasn't
//! ported yet.
//!
//! Each ported effect is a constant in a file of its own under `effects/`, listing the
//! moments it acts at. So far that's only switching in, which is all a battle's start
//! needs: Showdown's `onStart` for abilities and items, run when their holder comes in,
//! and `onAnySwitchIn`, run when anyone does. Each has Showdown's priority.
//!
//! An ability or item that Showdown has code for (`effects_with_code.rs`) and that isn't
//! listed here is unported: a battle stops with an error naming it as soon as a Pokémon
//! holding it comes in, rather than going on without it. [`QUIET_AT_START`] lists those
//! that need nothing yet: their code in Showdown can't do anything until the first turn,
//! which the engine can't play yet. Each was checked against Showdown's code. Once turns
//! can be played, they have to be ported or checked again.

mod abilities;
mod items;

use std::borrow::Cow;

use crate::battle::Battle;
use crate::{AbilityId, Effect, ItemId, PokemonId, StepError};

/// What an effect does at a moment, and its priority there: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct Hook {
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>,
}

/// The moments an effect acts at, each called with its holder.
#[derive(Clone, Copy)]
pub(crate) struct Hooks {
    /// Its holder comes onto the field: Showdown's `onStart`, run during `SwitchIn`.
    pub switch_in: Option<Hook>,
    /// Anyone comes onto the field: Showdown's `onAnySwitchIn`.
    pub any_switch_in: Option<Hook>,
}

impl Hooks {
    /// Nothing at all.
    pub const NONE: Self = Self {
        switch_in: None,
        any_switch_in: None,
    };
}

/// Abilities and items whose code in Showdown can't do anything before the first
/// turn: they have none, or only for things that can't happen at the start of a
/// battle, such as being hit, or an HP or status a Pokémon can't have yet.
const QUIET_AT_START: [&str; 16] = [
    // Abilities.
    "blaze",      // only changes Attack and Special Attack when they're used
    "earlybird",  // no code: sleep checks for it
    "immunity",   // only cures or prevents poison
    "levitate",   // no code: being grounded checks for it
    "lightmetal", // only changes weight
    "noguard",    // only changes accuracy and whether a move can hit
    "overgrow",   // only changes Attack and Special Attack when they're used
    "roughskin",  // only acts on being hit
    "sandveil",   // only changes accuracy, and stops sandstorm's damage
    "shielddust", // only stops moves' side effects
    // Items.
    "damprock",        // no code: rain checks for it
    "heatrock",        // no code: sun checks for it
    "icyrock",         // no code: snow checks for it
    "sitrusberry",     // only acts at half HP or less
    "smoothrock",      // no code: sandstorm checks for it
    "terrainextender", // no code: terrains check for it
];

/// What an ability does, or `None` if it isn't ported.
pub(crate) fn ability(id: AbilityId) -> Option<Hooks> {
    abilities::hooks(id.as_str()).or_else(|| quiet(Effect::Ability(id), id.as_str()))
}

/// What an item does, or `None` if it isn't ported.
pub(crate) fn item(id: ItemId) -> Option<Hooks> {
    items::hooks(id.as_str()).or_else(|| quiet(Effect::Item(id), id.as_str()))
}

/// Nothing, for an effect with nothing to do yet, or `None` if it needs porting.
fn quiet(effect: Effect, id: &str) -> Option<Hooks> {
    (QUIET_AT_START.contains(&id) || !effect.has_code()).then_some(Hooks::NONE)
}

/// The error for a Pokémon coming in with an ability or item the engine doesn't have.
pub(crate) fn unported(battle: &Battle<'_>, pokemon: PokemonId) -> Option<StepError> {
    let holder = battle.state.pokemon(pokemon);
    if ability(holder.ability()).is_none() {
        let name = &battle.patch.abilities[holder.ability().as_str()].name;
        return Some(StepError::Unported(Cow::Owned(format!("ability: {name}"))));
    }
    let item = holder.item()?;
    item_unported(battle, item)
}

fn item_unported(battle: &Battle<'_>, item: ItemId) -> Option<StepError> {
    if self::item(item).is_some() {
        return None;
    }
    let name = &battle.patch.items[item.as_str()].name;
    Some(StepError::Unported(Cow::Owned(format!("item: {name}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_effects_exist_and_arent_ported_too() {
        for id in QUIET_AT_START {
            let effect = AbilityId::new(id)
                .map(Effect::Ability)
                .or_else(|| ItemId::new(id).map(Effect::Item))
                .unwrap_or_else(|| panic!("{id} isn't an ability or item"));
            assert!(
                effect.has_code(),
                "{id} has no code, so it needn't be listed"
            );
            assert!(abilities::hooks(id).is_none() && items::hooks(id).is_none());
        }
    }
}
