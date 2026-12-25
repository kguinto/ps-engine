//! Eelevate, Mega Eelektross's ability: it keeps its holder off the ground, as Levitate
//! does (`grounded.rs`), and raises its holder's highest stat when its move makes a
//! Pokémon faint.
//!
//! The raise is Showdown's `onSourceAfterFaint`, run once the faint queue is resolved
//! (`after_faint.rs`), by how many Pokémon were in the queue, if a move made the last of
//! them faint, as Moxie's: `-ability|p1a: Eelektross|Eelevate|boost`, then
//! `-boost|p1a: Eelektross|atk|1`. The stat is the highest of the holder's stats as
//! they stand, without stages or other effects (Showdown's `getBestStat(true, true)`),
//! and the first in the order Attack, Defense, Special Attack, Special Defense, Speed
//! of those tied. At +6 already it says nothing (`stat_changes.rs`). It's breakable, so
//! it's passed over while someone else's move that ignores abilities is being used.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::{AbilityId, BoostStat, Effect, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    source_after_faint: Some(|battle, holder, length, by_move| {
        if !by_move {
            return Ok(());
        }
        let eelevate = Effect::Ability(AbilityId::new("eelevate").expect("an ability"));
        // A queue holds at most four, so it fits a stage.
        let raise = i8::try_from(length).expect("a short queue");
        let best = best_stat(battle, holder);
        battle.boost(holder, &[(best, raise)], Some(holder), eelevate, false)?;
        Ok(())
    }),
    ..Hooks::NONE
};

/// The holder's highest stat, without stages, the first of those tied: Showdown's
/// `getBestStat(true, true)`.
fn best_stat(battle: &Battle<'_>, holder: PokemonId) -> BoostStat {
    let stats = battle.state.pokemon(holder).stats();
    let order = [
        (BoostStat::Atk, stats.atk),
        (BoostStat::Def, stats.def),
        (BoostStat::Spa, stats.spa),
        (BoostStat::Spd, stats.spd),
        (BoostStat::Spe, stats.spe),
    ];
    let mut best = order[0];
    for candidate in order {
        if candidate.1 > best.1 {
            best = candidate;
        }
    }
    best.0
}
