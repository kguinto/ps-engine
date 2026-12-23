//! Sitrus Berry: eaten once its holder is down to half its HP or less, to heal a quarter
//! of its maximum HP, rounded down. Showdown checks whenever it checks for waiting
//! effects (`Update`): after each action, and after each hit of an attack, so it can be
//! eaten between the hits of a multi-hit move.
//!
//! Showdown asks effects whether it may heal first (`TryHeal`), as Heal Block does; none
//! that answer are ported.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::{Effect, ItemId, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: check,
    }),
    ..Hooks::NONE
};

#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(holder);
    let max = u32::from(pokemon.stats().hp);
    // Showdown: hp <= maxhp / 2, in floating point.
    if u32::from(pokemon.hp()) * 2 > max || !battle.eat_item(holder) {
        return Ok(());
    }
    let berry = Effect::Item(ItemId::new("sitrusberry").expect("an item"));
    battle.heal(holder, max / 4, (berry, holder));
    battle.use_up_item(holder);
    Ok(())
}
