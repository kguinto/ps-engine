//! What a Pokémon's abilities keep for the whole battle, through switching out and
//! changes of ability: Showdown's flags on the Pokémon itself, such as `syrupTriggered`,
//! rather than in its `abilityState`, which leaving the field clears.
//!
//! Each is set once and never cleared. Showdown clears `heroMessageDisplayed` as Zero to
//! Hero changes the forme, but it can't have been set before then
//! (`effects/abilities/zerotohero.rs`).

use super::Pokemon;

impl Pokemon {
    /// Whether its Supersweet Syrup has acted in this battle, so it won't again.
    #[must_use]
    pub const fn syrup_triggered(&self) -> bool {
        self.syrup_triggered
    }

    /// Whether its Battle Bond has acted in this battle, so it won't again.
    #[must_use]
    pub const fn bond_triggered(&self) -> bool {
        self.bond_triggered
    }

    /// Whether its Zero to Hero has said, as it came in, that it changed forme, so it
    /// won't again.
    #[must_use]
    pub const fn hero_message_displayed(&self) -> bool {
        self.hero_message_displayed
    }

    pub(crate) const fn set_syrup_triggered(&mut self) {
        self.syrup_triggered = true;
    }

    pub(crate) const fn set_bond_triggered(&mut self) {
        self.bond_triggered = true;
    }

    pub(crate) const fn set_hero_message_displayed(&mut self) {
        self.hero_message_displayed = true;
    }
}
