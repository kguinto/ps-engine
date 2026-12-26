//! Illusion: its holder comes in disguised as another of its side's Pokémon
//! (`illusion.rs`, which chooses who as it comes in, from `send_out.rs`), until something
//! breaks the disguise.
//!
//! An attack that hurts the holder breaks it (`onDamagingHit`), so a substitute taking
//! the hit doesn't, nor a move that does no damage. So does the ability ending, other
//! than as its holder switches out: Gastro Acid suppressing it, or a move or an ability
//! giving the holder another (`onEnd`, `ability_end.rs`). Breaking it says `replace`, with
//! what the holder really is, then `-end … Illusion`. Showdown's Neutralizing Gas would
//! break it too, but isn't ported. As the holder faints, the disguise just drops
//! (`onFaint`), after the `faint` line has named it as the Pokémon it looked like, so
//! nothing more is said; `faint.rs` does that, outside the `Faint` event.

use crate::ability_end::Ending;
use crate::effects::{DamagingHit, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, _, _| {
            battle.break_disguise(holder);
            Ok(())
        },
    }),
    end: Some(|battle, holder, ending| {
        if ending != Ending::CalledBack {
            battle.break_disguise(holder);
        }
        Ok(())
    }),
    ..Hooks::NONE
};
