//! Mirror Herb: used up to copy the raises a foe's stats get, once the moment that raised
//! them is over.
//!
//! Showdown's `onFoeAfterBoost` (`after_boost.rs`) notes each foe's raises in the
//! item's state (`copied_boosts.rs`). Once any is noted, whichever comes first of
//! `onAnySwitchIn` (priority -3), `onAnyAfterMove`, `onAnyAfterMega` and `onResidual`
//! (order 29) uses the item: its `-enditem` line, then the raises, each naming it,
//! `-boost|p1a: Snorlax|atk|2|[from] item: Mirror Herb`, then it's gone, as any item used
//! up (`held_items.rs`).
//!
//! Showdown names as the raises' cause whoever the event that used the item was about,
//! which the engine doesn't keep. That only counts when the holder's Contrary turns them
//! into drops and a Flower Veil beside it might keep them out, so the battle stops then.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::copied_boosts;
use crate::effects::{Hook, Hooks, Residual};
use crate::{Effect, ItemId, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    foe_after_boost: Some(|battle, holder, attempt| {
        if copied_boosts::to_copy(attempt) {
            battle.update_item_state(holder, |state| {
                state.copied.note(attempt);
            });
        }
        Ok(())
    }),
    any_switch_in: Some(Hook {
        priority: -3,
        run: make,
    }),
    any_after_move: Some(Hook {
        priority: 0,
        run: make,
    }),
    any_after_mega: Some(Hook {
        priority: 0,
        run: make,
    }),
    residual: Some(Residual {
        order: 29,
        sub_order: 8,
        run: make,
    }),
    ..Hooks::NONE
};

/// Uses the item to make the raises copied, if any is noted.
fn make(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let copied = battle.state.pokemon(holder).item_state.copied;
    if copied.is_empty() {
        return Ok(());
    }
    if battle.copied_drops_unsure(holder) {
        return Err(StepError::Unported(Cow::Borrowed(
            "Mirror Herb's raises turned into drops by Contrary beside Flower Veil",
        )));
    }
    if !battle.use_item(holder) {
        return Ok(());
    }
    let mirror_herb = Effect::Item(ItemId::new("mirrorherb").expect("an item"));
    battle.boost(holder, copied.changes(), Some(holder), mirror_herb, false)?;
    battle.use_up_item(holder)
}
