//! Shell Bell: once its holder's attack is done, heals it by an eighth of the HP the
//! attack took, over all its targets and hits, rounded down and at least 1. Showdown
//! names the Pokémon the attack was aimed at as the source.
//!
//! Showdown doesn't heal a holder that's being forced out, as by a foe's Red Card, which
//! isn't ported.

use crate::battle::Battle;
use crate::effects::{AfterMoveSecondarySelf, Hooks, Used};
use crate::{Effect, ItemId, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    after_move_secondary_self: Some(AfterMoveSecondarySelf {
        priority: -1,
        run: heal,
    }),
    ..Hooks::NONE
};

fn heal(battle: &mut Battle<'_>, holder: PokemonId, used: &Used<'_>) {
    if used.total_damage == 0 || battle.forced_out(holder) {
        return;
    }
    let item = Effect::Item(ItemId::new("shellbell").expect("an item"));
    battle.heal(holder, (used.total_damage / 8).max(1), (item, used.target));
}
