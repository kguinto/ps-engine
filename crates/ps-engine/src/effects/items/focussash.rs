//! Focus Sash: used up to leave its holder with 1 HP when an attack would knock it out
//! from full HP. Damage from anything but an attack goes through. Showdown asks it after
//! the other effects that change damage taken (priority -40), such as Endure's.

use crate::battle::Battle;
use crate::effects::{Damage, Hooks};
use crate::{Effect, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: -40,
        run: |battle, holder, damage, cause| Some(hang_on(battle, holder, damage, cause)),
    }),
    ..Hooks::NONE
};

fn hang_on(battle: &mut Battle<'_>, holder: PokemonId, damage: u32, cause: Option<Effect>) -> u32 {
    let pokemon = battle.state.pokemon(holder);
    let hp = u32::from(pokemon.hp());
    if !crate::changes::by_move(cause)
        || hp != u32::from(pokemon.stats().hp)
        || damage < hp
        || !battle.use_item(holder)
    {
        return damage;
    }
    // The calculation this is in can't return an error.
    if let Err(error) = battle.use_up_item(holder) {
        battle.stop_later(error);
    }
    hp - 1
}
