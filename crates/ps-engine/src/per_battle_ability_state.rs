//! What a Pokémon's abilities keep for the whole battle: [`PerBattleAbilityState`], the
//! marks Showdown keeps on the Pokémon itself, such as `syrupTriggered`, rather than in
//! its `abilityState` (`current_ability_state.rs`), which a change of ability or leaving
//! the field clears.
//!
//! It's a struct of flags rather than an enum because several can be set at once: each
//! outlasts switching out and changes of ability, so a Pokémon can gather marks from
//! abilities it has had one after another. Each ability reads and sets its own flag in its
//! own file (`effects/abilities/`), through one write (`update_per_battle_ability_state`,
//! in `state/writes/pokemon.rs`).
//!
//! Each flag is set once and never cleared. Showdown clears `heroMessageDisplayed` as Zero
//! to Hero changes the forme, but it can't have been set before then
//! (`effects/abilities/zerotohero.rs`).

use serde::{Deserialize, Serialize};

/// What a Pokémon's abilities keep for the whole battle: whether each ability that acts
/// only once in a battle has acted.
///
/// Every flag starts `false`, is set once, and then lasts the rest of the battle, through
/// switching out and changes of ability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct PerBattleAbilityState {
    /// Whether its Supersweet Syrup has lowered its foes' evasion in this battle, so it
    /// won't again, even if it gets the ability back: Showdown's `syrupTriggered`. Lasts
    /// the whole battle.
    pub supersweet_syrup_used: bool,
    /// Whether its Battle Bond has raised its stats in this battle, so it won't again:
    /// Showdown's `bondTriggered`. Lasts the whole battle.
    pub battle_bond_used: bool,
    /// Whether its Zero to Hero has said, as it came in, that it changed forme, so it
    /// won't say so again: Showdown's `heroMessageDisplayed`. Only the message is limited
    /// to once; the change of forme isn't. Lasts the whole battle.
    pub zero_to_hero_shown: bool,
}
