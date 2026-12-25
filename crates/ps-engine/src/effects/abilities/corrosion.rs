//! Corrosion: its holder can poison anyone, badly or not, even a Poison or Steel type.
//!
//! It has no handlers. Showdown checks for it as a status is given, skipping every
//! immunity to poison when the Pokémon giving it has Corrosion (`set_status.rs`). Effects
//! that stop poison, such as Immunity and Safeguard, still do.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
