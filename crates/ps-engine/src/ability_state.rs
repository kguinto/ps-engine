//! What a Pokémon's ability keeps of its own: [`AbilityState`], Showdown's
//! `abilityState`, which each ability that needs it reads and writes in its own file
//! (`effects/abilities/`). It starts anew whenever its holder gets an ability or comes in
//! (`pokemon.rs`), and is written through `state/writes/pokemon.rs`.

use serde::{Deserialize, Serialize};

use crate::copied_boosts::CopiedBoosts;
use crate::{ItemId, PokemonId};

/// What a Pokémon's ability keeps of its own, as Showdown's `abilityState`, for the
/// abilities that need it.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a different ability's own state, not states of one thing"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityState {
    /// Whether the ability has started, for one whose state says so: Trace's `seek`,
    /// waiting for something to copy, and Unnerve's `unnerved`.
    #[serde(default)]
    pub seeking: bool,
    /// Whether Ripen has seen its holder eat a berry that halves a hit, and is waiting to
    /// halve that hit again: Ripen's `berryWeaken`.
    #[serde(default)]
    pub berry_weaken: bool,
    /// How many more ends of turn Slow Start halves its holder's Attack and Speed for, or
    /// Cud Chew waits before eating its berry again: Showdown's `counter`. 0 once it has
    /// worn off.
    #[serde(default)]
    pub counter: u8,
    /// How many of its side's Pokémon had fainted as Supreme Overlord started, up to 5:
    /// Showdown's `fallen`. 0 if none had.
    #[serde(default)]
    pub fallen: u8,
    /// Whether Disguise has taken a hit, and is waiting to change its holder into its
    /// busted forme: Disguise's `busted`.
    #[serde(default)]
    pub busted: bool,
    /// Whether a hit of the move in use has met Disguise, so that its later hits are
    /// neutral too: Champions' `neutral` before patch 2026.6.17. It stays after the move,
    /// until the next move's first hit wipes it.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub neutral: bool,
    /// The berry Cud Chew will eat again: Showdown's `berry`.
    #[serde(default)]
    pub berry: Option<ItemId>,
    /// The raises Opportunist has copied from foes and not yet made, once it has seen a
    /// foe's stats change, even if none was a raise: Showdown's `boosts`
    /// (`copied_boosts.rs`).
    #[serde(default)]
    pub copied: Option<CopiedBoosts>,
    /// Whether Berserk's holder has been hurt by a move that hits once, and Berserk is
    /// waiting for the move to be done before letting it eat a berry that heals:
    /// Showdown's `checkedBerserk` set to `false`.
    #[serde(default)]
    pub berserk_waiting: bool,
    /// Whether Protean or Libero has changed its holder's type since the ability started:
    /// Showdown's `protean` and `libero`.
    #[serde(default)]
    pub changed_type: bool,
    /// Who Illusion disguises its holder as, while it does: Showdown's `illusion`, which
    /// it keeps on the Pokémon, but which lasts no longer than the ability's state, except
    /// off the field before patch 2026.12.2 (`illusion.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub illusion: Option<PokemonId>,
}

impl AbilityState {
    /// Nothing kept, as an ability starts.
    pub const NONE: Self = Self {
        seeking: false,
        berry_weaken: false,
        counter: 0,
        fallen: 0,
        busted: false,
        neutral: false,
        berry: None,
        copied: None,
        berserk_waiting: false,
        changed_type: false,
        illusion: None,
    };
}
