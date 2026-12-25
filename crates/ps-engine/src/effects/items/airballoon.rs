//! Air Balloon: keeps its holder off the ground, so Ground moves miss it
//! (`grounded.rs`), until a move hits it. It announces itself as its holder comes in, or
//! is given it (`-item|p2a: Heatran|Air Balloon`), unless Gravity is in force. It pops
//! (`-enditem`) once an attack has hurt its holder, even by 0 HP and even if the hit
//! knocked it out, and once a move hits its holder's substitute. Popping runs
//! `AfterUseItem` as using an item up does, so Symbiosis can give its holder another
//! (`held_items.rs`), but Showdown doesn't keep a popped balloon as the last item its
//! holder used.
//!
//! Showdown says nothing as it comes in for a holder whose item does nothing, as under
//! Klutz, Embargo or Magic Room; none of those is ported.

use crate::battle::Battle;
use crate::effects::{DamagingHit, Hook, Hooks};
use crate::{Arg, Effect, ItemId, LineKind, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: announce,
    }),
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, _, _| pop(battle, holder),
    }),
    after_sub_damage: Some(pop),
    ..Hooks::NONE
};

#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn announce(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    // Showdown asks `ignoringItem` here itself, as `Start` runs for an ignored item.
    if !battle.ignoring_item(holder) && !crate::moves::gravity::on(battle) {
        let balloon = ItemId::new("airballoon").expect("an item");
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Effect(Effect::Item(balloon)),
        ];
        battle.add(LineKind::Item, args);
    }
    Ok(())
}

fn pop(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    battle.pop_item(holder)
}
