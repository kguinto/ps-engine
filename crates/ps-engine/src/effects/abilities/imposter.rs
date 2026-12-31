//! Imposter: as its holder comes in, it transforms into the foe facing it
//! (`transform.rs`), saying `-transform|p1a: Ditto|p2b: Lucario|[from] ability:
//! Imposter`.
//!
//! The foe facing it is Showdown's `side.foe.active[active.length - 1 - position]`: the
//! one opposite in singles, and across in doubles, so the holder on the left copies the
//! foe on the right. If nobody is there, nothing happens; if that foe has fainted and
//! not been replaced, the transformation fails, saying nothing, as against a foe behind a
//! substitute.
//!
//! It's Showdown's `onSwitchIn`, with no `onStart`, so given by a move such as Skill
//! Swap it does nothing.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect, Position};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let Some(position) = battle.state.position(holder) else {
                return Ok(());
            };
            let slots = battle.state.slots();
            let place = slots
                .iter()
                .position(|slot| *slot == position.slot)
                .expect("a Pokémon on the field has a slot");
            let facing = Position::new(holder.side.foe(), slots[slots.len() - 1 - place]);
            let Some(target) = battle.state.at(facing) else {
                return Ok(());
            };
            let imposter = Effect::Ability(AbilityId::new("imposter").expect("an ability"));
            battle.transform_into(holder, target, Some(imposter))?;
            Ok(())
        },
    }),
    // Showdown has no `onStart` for it, so it does nothing when given mid-battle.
    start: Some(Hook {
        priority: 0,
        run: |_, _| Ok(()),
    }),
    ..Hooks::NONE
};
