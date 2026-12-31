//! What a Pokémon's current ability keeps of its own: [`CurrentAbilityState`], Showdown's
//! `abilityState`. It's one value, since a Pokémon has one ability at a time, with a case
//! for each ability that keeps something, holding only what that ability keeps. Each
//! ability reads and writes its own case in its own file (`effects/abilities/`), and
//! Illusion's disguise is in `illusion.rs`. It goes back to [`CurrentAbilityState::None`]
//! whenever its holder gets an ability or leaves the field (`pokemon.rs`), and is written
//! through `state/writes/pokemon.rs`.
//!
//! A case whose ability has nothing left to keep goes back to `None` rather than staying
//! with empty fields, so `None` is the one value for "nothing kept". Opportunist is the
//! exception: Showdown keeps its state once it has seen a foe's stats change, even with no
//! raise in it, and acts on that.

use serde::{Deserialize, Serialize};

use crate::copied_boosts::CopiedBoosts;
use crate::{ItemId, PokemonId};

/// What a Pokémon's current ability keeps of its own, as Showdown's `abilityState`: a case
/// for each ability that keeps something.
///
/// It lasts until the ability changes or its holder leaves the field, whichever comes
/// first, and then goes back to [`CurrentAbilityState::None`]. The one exception is
/// Illusion before patch 2026.12.2, whose disguise is kept while its holder is off the
/// field, and dropped as it comes back in (`illusion.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CurrentAbilityState {
    /// Nothing kept, as an ability starts.
    #[default]
    None,
    /// Trace has started and is waiting for something to copy: Showdown's `seek`.
    TraceSeeking,
    /// Unnerve has started, so its holder's foes can't eat berries: Showdown's
    /// `unnerved`.
    Unnerved,
    /// Slow Start is halving its holder's Attack and Speed: Showdown's `counter`.
    SlowStart {
        /// How many more ends of turn it does, from 5. Never 0: once it wears off, the
        /// state is [`CurrentAbilityState::None`].
        turns_left: u8,
    },
    /// Cud Chew will eat a berry its holder ate again.
    CudChew {
        /// The berry: Showdown's `berry`.
        berry: ItemId,
        /// How many more ends of turn it waits before eating it: Showdown's `counter`. 0
        /// only while it eats it.
        turns_left: u8,
    },
    /// Ripen has seen its holder eat a berry that halves a hit, and is waiting to halve
    /// that hit again: Showdown's `berryWeaken`.
    RipenHalvingHit,
    /// Supreme Overlord's count of its side's fainted Pokémon as it started: Showdown's
    /// `fallen`.
    SupremeOverlord {
        /// How many, from 1 up to 5. With none, nothing is kept.
        fallen: u8,
    },
    /// Disguise has taken a hit, or a hit has met it.
    Disguise {
        /// Whether it has taken a hit, and is waiting to change its holder into its busted
        /// forme: Showdown's `busted`.
        busted: bool,
        /// Whether a hit of the move in use has met it, so that its later hits are neutral
        /// too: Champions' `neutral` before patch 2026.6.17. It stays after the move, until
        /// the next move's first hit wipes it.
        neutral: bool,
    },
    /// Opportunist has seen a foe's stats change, and waits to copy the raises.
    Opportunist {
        /// The raises copied from foes and not yet made, which can be none: Showdown's
        /// `boosts` (`copied_boosts.rs`).
        copied: CopiedBoosts,
    },
    /// Berserk's holder has been hurt by a move that hits once, and Berserk is waiting for
    /// the move to be done before letting it eat a berry that heals: Showdown's
    /// `checkedBerserk` set to `false`.
    BerserkWaiting,
    /// Protean or Libero has changed its holder's type since the ability started:
    /// Showdown's `protean` and `libero`.
    TypeChanged,
    /// Illusion disguises its holder: Showdown's `illusion`, which it keeps on the
    /// Pokémon, but which lasts no longer than the ability's state, except off the field
    /// before patch 2026.12.2 (`illusion.rs`).
    Illusion {
        /// Who it looks like.
        looks_like: PokemonId,
    },
}
