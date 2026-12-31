//! Beat Up: one hit for its user and for each other Pokémon on its user's team that
//! hasn't fainted and has no status, each hit with that Pokémon's power: 5 more than a
//! tenth of its species' base Attack, rounded down.
//!
//! Its `onModifyMove`, which runs alone as the move's own (`modify_move.rs`), lists them
//! as the move is used, in the order of the team as it stands (`Side::lineup`), which
//! switching changes, and makes the move hit that many times: Showdown's `allies` and
//! `multihit`. The user counts even with a status. The list is kept on the move
//! (`Usable::allies`) and doesn't change as it hits: Showdown's `basePowerCallback`
//! takes the next on the list for each hit, so a hit's power is that of the Pokémon at
//! its place on the list. The species is the one the Pokémon was entered as
//! (`Pokemon::entered_species`), Showdown's `set.species`, not a forme it has changed
//! into, as by Mega Evolution. Hits stop early as any multi-hit move's do (`attack.rs`),
//! once the target is out of HP, and the hit count then says how many it took.

use std::borrow::Cow;

use ps_data::MultiHit;

use super::AttackHooks;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{PokemonId, StepError};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let place = usize::from(hit.moment.hit.unwrap_or(1)) - 1;
        // Unreachable: Showdown's `onModifyMove` sets the hit count to the length of the
        // list, a fixed number that Skill Link and Loaded Dice don't change, and Parental
        // Bond doesn't add a hit to a multi-hit move, so no hit outruns the list.
        let Some(&ally) = hit.usable.allies.get(place) else {
            return Err(StepError::Unported(Cow::Borrowed(
                "a hit of Beat Up with no Pokémon left on its list",
            )));
        };
        let species = battle.state.pokemon(ally).entered_species();
        let attack = battle.patch.pokedex[species.data_id()].base_stats.atk;
        Ok(5 + u32::from(attack) / 10)
    }),
    ..AttackHooks::NONE
};

/// What it does at the moments the event runner runs: its `onModifyMove`.
pub(super) const EVENTS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: list_allies,
    }),
    ..Hooks::NONE
};

/// Lists the Pokémon that hit, and makes the move hit once for each.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn list_allies(
    battle: &mut Battle<'_>,
    _: Bearer,
    user: PokemonId,
    _: Option<PokemonId>,
    usable: &mut Usable,
) -> Result<bool, StepError> {
    let side = user.side;
    usable.allies = battle
        .state
        .side(side)
        .lineup()
        .iter()
        .map(|&index| PokemonId { side, index })
        .filter(|&id| {
            let pokemon = battle.state.pokemon(id);
            id == user || (pokemon.hp() > 0 && pokemon.status().is_none())
        })
        .collect();
    let hits = u8::try_from(usable.allies.len()).expect("a team has at most 6");
    usable.multihit = Some(MultiHit::Fixed(hits));
    Ok(true)
}
