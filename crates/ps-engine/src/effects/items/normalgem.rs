//! Normal Gem: used up as its holder's Normal attack is about to hit a target other than
//! itself, to make that attack 30% stronger (×5325/4096). It starts Showdown's `gem`
//! condition on the holder for the rest of the turn, which gives the boost before
//! Helping Hand and the terrain (`damage.rs`).
//!
//! It's used up for the first target of a spread move, so the boost goes to every
//! target, and for each hit of a multi-hit move only the first uses it. Showdown also
//! skips the Pledge moves, which aren't in Champions.

use ps_data::MoveCategory;

use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::Hooks;
use crate::trace::Holding;
use crate::{EffectName, PokemonId, Remaining, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    source_try_primary_hit: Some(use_gem),
    ..Hooks::NONE
};

fn use_gem(battle: &mut Battle<'_>, holder: PokemonId, hit: &Hit<'_>) {
    if hit.target == holder
        || hit.usable.data.category == MoveCategory::Status
        || hit.kind() != TypeName::Normal
        || !battle.use_gem(holder, hit.usable.id)
    {
        return;
    }
    battle.use_up_item(holder);
    // It lasts until the end of the turn. Showdown doesn't start it again if it's there
    // already, which takes a second gem in one turn.
    let gem = EffectName::new("gem").expect("a condition");
    if !battle.state.pokemon(holder).volatiles().contains_key(&gem) {
        battle.set_condition(Holding::Pokemon(holder), gem, Remaining::Turns(1));
    }
}
