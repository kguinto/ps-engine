//! Leftovers: heals its holder by a sixteenth of its maximum HP, at least 1, at the end
//! of each turn (Showdown's `onResidual`, order 5 and sub-order 4), with
//! `[from] item: Leftovers`. A holder at full HP heals nothing and nothing is said.
//!
//! A holder with Ripen says so first, `-activate|…|ability: Ripen`, even at full HP:
//! Ripen's `onTryHeal` names Leftovers, and Showdown runs it before checking the HP. It
//! doesn't double the healing, as Leftovers isn't a berry.
//!
//! Grassy Terrain's healing is in the same step, at sub-order 2, so between Pokémon with
//! the same recorded speed the terrain goes first, and holders otherwise go fastest first
//! (`end_of_turn.rs`).

use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::{Hooks, Residual};
use crate::{AbilityId, Arg, Effect, ItemId, LineKind, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 5,
        sub_order: 4,
        run: |battle, holder| {
            heal(battle, holder);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

fn heal(battle: &mut Battle<'_>, holder: PokemonId) {
    let ripen = AbilityId::new("ripen").expect("an ability");
    if battle.state.pokemon(holder).ability() == ripen {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(Effect::Ability(ripen)),
        ];
        battle.add(LineKind::Activate, args);
    }
    let max = u32::from(battle.state.pokemon(holder).stats().hp);
    let item = Effect::Item(ItemId::new("leftovers").expect("an item"));
    battle.heal(holder, hp_share(max, 1, 16), (item, holder));
}
