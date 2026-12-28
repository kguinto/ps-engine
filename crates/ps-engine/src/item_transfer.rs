//! Taking a Pokémon's item and giving it one, as Showdown's `takeItem` and `setItem`:
//! the operation every effect that moves items between Pokémon is built on, as Trick
//! (`moves/trick.rs`), Pickpocket, Pickup and Symbiosis are.
//!
//! Taking ([`Battle::take_item`]) asks the holder's effects, its side's and the field's
//! whether the item may go (`TakeItem`), naming who takes it: Sticky Hold says no to
//! anyone else, a Mega Stone to a Pokémon that could Mega Evolve with it, and Unburden
//! starts as it's asked, even if the stone then says no, as the ability answers before
//! the item. If they let it go, the item is taken with its state emptied. Showdown would
//! then run the item's `End` and an `AfterTakeItem` event, but the only item in Champions
//! with an `End`, Mirror Herb, uses it to forget the raises it noted, which emptying the
//! state does already, and no effect answers `AfterTakeItem`. Taking an item doesn't
//! make it the last item its holder used (`item_history.rs`).
//!
//! Giving ([`Battle::set_item`]) works only on a Pokémon on the field with HP left. The
//! item gets a new state (`numbering.rs`) and starts as if its holder had come in
//! (`Start`): an Air Balloon announces itself, and a Choice item ends its holder's choice
//! lock. Before giving an item it took, an effect asks the item itself
//! ([`Battle::item_lets_go`], Showdown's `singleEvent('TakeItem')`), as a Mega Stone
//! won't go to a Pokémon that could Mega Evolve with it. When that or the giving fails,
//! Showdown writes the item straight back to the Pokémon it was taken from
//! ([`Battle::put_item_back`]), its state still emptied.
//!
//! A move that takes an item calls [`Battle::take_item`] and writes its own lines. Knock
//! Off names the holder itself as the taker, as Showdown's does, and Sticky Hold tells
//! it by the move being used (`moves/knockoff.rs`). Thief and Magician name the Pokémon
//! that steals the item, then give it the item themselves, putting it back if that
//! fails (`moves/thief.rs`, `effects/abilities/magician.rs`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::event_runner;
use crate::trace::Bearer;
use crate::{Effect, Handler, ItemId, PokemonId, StepError};

/// What came of trying to take a Pokémon's item: Showdown's `takeItem` returns
/// `undefined`, `false` or the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    /// It had no item.
    Nothing,
    /// An effect kept it.
    Kept,
    /// It was taken.
    Took(ItemId),
}

impl Battle<'_> {
    /// Takes a Pokémon's item for `taker`, which may be the Pokémon itself, as Showdown's
    /// `takeItem`, once its effects let it go (`TakeItem`).
    ///
    /// # Errors
    ///
    /// If an effect asked returns one.
    pub(crate) fn take_item(
        &mut self,
        holder: PokemonId,
        taker: PokemonId,
    ) -> Result<Taken, StepError> {
        let Some(item) = self.state.pokemon(holder).item() else {
            return Ok(Taken::Nothing);
        };
        if !self.take_item_event(holder, taker, item)? {
            return Ok(Taken::Kept);
        }
        self.write_item_lost(holder, item);
        self.forget_item_order(holder);
        Ok(Taken::Took(item))
    }

    /// Whether an item that was taken lets itself be given to `receiver` by `giver`:
    /// its own `onTakeItem`, run alone (Showdown's `singleEvent('TakeItem')`), as a Mega
    /// Stone says no to a Pokémon that could Mega Evolve with it.
    ///
    /// # Errors
    ///
    /// If the item's handler returns one.
    pub(crate) fn item_lets_go(
        &mut self,
        item: ItemId,
        receiver: PokemonId,
        giver: PokemonId,
    ) -> Result<bool, StepError> {
        let Some(take) = effects::item(item).and_then(|hooks| hooks.take_item) else {
            return Ok(true);
        };
        let holder = Bearer::Pokemon(giver);
        self.run_single_event(Effect::Item(item), holder, Handler::TakeItem, |battle| {
            take(battle, item, receiver, giver)
        })
    }

    /// Gives a Pokémon an item, as Showdown's `setItem`, and says whether it did: only
    /// to one on the field with HP left. The item starts as if its holder had come in.
    ///
    /// # Errors
    ///
    /// If the item needs something unported as it starts.
    pub(crate) fn set_item(&mut self, holder: PokemonId, item: ItemId) -> Result<bool, StepError> {
        if self.state.pokemon(holder).hp() == 0 || self.state.position(holder).is_none() {
            return Ok(false);
        }
        self.write_item(holder, Some(item));
        self.number_item(holder);
        if let Some(start) = effects::item(item).and_then(|hooks| hooks.switch_in) {
            let effect = Effect::Item(item);
            self.trace_handler(effect, Bearer::Pokemon(holder), Handler::Start);
            (start.run)(self, holder)?;
        }
        Ok(true)
    }

    /// Puts an item that was taken back on the Pokémon it was taken from, when giving
    /// it failed, as Showdown writes `item` straight back: nothing starts, and its state
    /// stays emptied.
    pub(crate) fn put_item_back(&mut self, holder: PokemonId, item: ItemId) {
        self.write_item(holder, Some(item));
    }

    /// Gives a Pokémon's item to another, as Symbiosis does, and says whether it did. A
    /// Pokémon can give its item to itself, which empties its state and starts it again.
    ///
    /// The giver's effects are asked first ([`Battle::take_item`]); if they say no, the
    /// giver keeps it as it was. Then the item itself ([`Battle::item_lets_go`]); if it
    /// says no, or the Pokémon getting it can't ([`Battle::set_item`]), the giver gets it
    /// back with its state emptied.
    ///
    /// # Errors
    ///
    /// If an effect asked returns one, or the item needs something unported as it
    /// starts.
    pub(crate) fn give_item(
        &mut self,
        giver: PokemonId,
        receiver: PokemonId,
    ) -> Result<bool, StepError> {
        let Taken::Took(item) = self.take_item(giver, giver)? else {
            return Ok(false);
        };
        if !self.item_lets_go(item, receiver, giver)? || !self.set_item(receiver, item)? {
            self.put_item_back(giver, item);
            return Ok(false);
        }
        Ok(true)
    }

    /// Showdown's `TakeItem`, as a Pokémon's item is about to be taken by `taker`:
    /// whether the effects of the Pokémon, its side and the field let it go. A Pokémon
    /// has one ability and one item, which answer in that order, and no side's or field's
    /// condition in Champions answers, so nothing can tie. No effect in Champions has an
    /// `onAllyTakeItem`, `onFoeTakeItem`, `onAnyTakeItem` or `onSourceTakeItem`.
    fn take_item_event(
        &mut self,
        holder: PokemonId,
        taker: PokemonId,
        item: ItemId,
    ) -> Result<bool, StepError> {
        let hook = |hooks: &Hooks| hooks.take_item.map(|run| (0, run));
        let mut found = event_runner::on_pokemon(self, holder, Handler::TakeItem, hook);
        found.extend(event_runner::on_side(
            &self.state,
            holder.side,
            Handler::TakeItem,
            hook,
        ));
        found.extend(event_runner::on_field(&self.state, Handler::TakeItem, hook));
        let mut allowed = true;
        self.run_untied_event(found, |battle, handler| {
            allowed = (handler.hook)(battle, item, holder, taker)?;
            Ok(if allowed {
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            })
        })?;
        Ok(allowed)
    }
}
