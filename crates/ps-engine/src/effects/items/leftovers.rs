//! Leftovers: heals its holder by a sixteenth of its maximum HP, at least 1, at the end
//! of each turn (Showdown's `onResidual`, order 5 and sub-order 4), with
//! `[from] item: Leftovers`. A holder at full HP heals nothing and nothing is said.
//!
//! A holder with Ripen says so first, `-activate|…|ability: Ripen`, even at full HP:
//! Ripen's `onTryHeal` names Leftovers, and Showdown asks it before checking the HP
//! (`try_heal.rs`). It doesn't double the healing, as Leftovers isn't a berry.
//!
//! Grassy Terrain's healing is in the same step, at sub-order 2, so between Pokémon with
//! the same recorded speed the terrain goes first, and holders otherwise go fastest first
//! (`end_of_turn.rs`).

use crate::arithmetic::hp_share;
use crate::effects::{Hooks, Residual};
use crate::{Effect, ItemId};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 5,
        sub_order: 4,
        run: |battle, holder| {
            let max = u32::from(battle.state.pokemon(holder).stats().hp);
            let item = Effect::Item(ItemId::new("leftovers").expect("an item"));
            battle.heal(holder, hp_share(max, 1, 16), (item, holder))?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
