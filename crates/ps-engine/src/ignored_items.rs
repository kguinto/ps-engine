//! Items that do nothing for a while: Showdown's `ignoringItem`, and its `hasItem`,
//! which asks it.
//!
//! In Champions a Pokémon ignores its item while Magic Room is there
//! (`moves/magicroom.rs`), while it has Klutz (`effects/abilities/klutz.rs`) that isn't
//! suppressed, and while it's off the field.
//! Showdown leaves an ignored item's handlers out of every event but `Start` and
//! `TakeItem` (`effects.rs`'s `of` and `of_for`, which the event runner asks, and the
//! effects that act as Pokémon come in, `switch_in.rs`): so a Mega Stone still can't be
//! taken from a Pokémon that could Mega Evolve with it, and an item given to a Klutz
//! holder still starts, though Air Balloon's start asks again and says nothing. A berry
//! flung at a Klutz holder is eaten, but does nothing (`held_items.rs`). Checks made in
//! place ask [`Battle::has_item`] or [`Battle::ignoring_item`], as Showdown asks
//! `hasItem` or `ignoringItem`: the items that make weather, terrain, screens and partial
//! trapping last longer, Iron Ball and Air Balloon on whether their holder is on the
//! ground, a Choice item's lock, the Metronome item's count, and Fling's check for
//! something to throw. Checks that read the item itself, as Knock Off's, Thief's and
//! Mega Evolution's do, see it as usual.
//!
//! Embargo would make a Pokémon ignore its item too, and isn't in Champions, nor are the
//! Primal Orbs, which are never ignored, or the items Klutz doesn't stop.

use crate::PokemonId;
use crate::battle::Battle;

impl Battle<'_> {
    /// Whether a Pokémon ignores its item: it's off the field or not active there
    /// (`revival.rs`), Magic Room is there, or it has Klutz that isn't suppressed.
    /// Showdown's `ignoringItem`, which is the same for Fling's check.
    pub(crate) fn ignoring_item(&self, holder: PokemonId) -> bool {
        self.state.position(holder).is_none()
            || self.inactive_in_slot.contains(&holder)
            || crate::moves::magicroom::on(self)
            || self.ability_works(holder, "klutz")
    }

    /// Whether a Pokémon holds the item `id` and doesn't ignore it: Showdown's `hasItem`.
    pub(crate) fn has_item(&self, holder: PokemonId, id: &str) -> bool {
        self.state
            .pokemon(holder)
            .item()
            .is_some_and(|item| item.as_str() == id)
            && !self.ignoring_item(holder)
    }
}
