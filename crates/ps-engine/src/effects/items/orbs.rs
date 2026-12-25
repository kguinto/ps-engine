//! Flame Orb and Toxic Orb: each gives its holder a status at the end of each turn, a
//! burn or toxic poison.
//!
//! Showdown's `onResidual`, order 28 and sub-order 3 (`end_of_turn.rs`), which tries to
//! give the status as Showdown's `trySetStatus`, by the holder itself through the item:
//! `-status|p1a: Ursaluna|brn|[from] item: Flame Orb`. A holder that has a status
//! already, or can't have this one, as a Fire type can't be burned, fails silently, and
//! the effects that keep a status off do so; a holder's own item isn't stopped by
//! Safeguard.

use crate::effects::{Hooks, Residual};
use crate::{Effect, ItemId, PokemonId, StatusId, StepError};

/// Flame Orb.
pub(super) const FLAME_ORB: Hooks =
    orb(|battle, holder| give(battle, holder, "flameorb", StatusId::Brn));

/// Toxic Orb.
pub(super) const TOXIC_ORB: Hooks =
    orb(|battle, holder| give(battle, holder, "toxicorb", StatusId::Tox));

const fn orb(run: fn(&mut crate::battle::Battle<'_>, PokemonId) -> Result<(), StepError>) -> Hooks {
    Hooks {
        residual: Some(Residual {
            order: 28,
            sub_order: 3,
            run,
        }),
        ..Hooks::NONE
    }
}

fn give(
    battle: &mut crate::battle::Battle<'_>,
    holder: PokemonId,
    id: &'static str,
    status: StatusId,
) -> Result<(), StepError> {
    let item = Effect::Item(ItemId::new(id).expect("an item"));
    battle.try_set_status(holder, status, holder, item)?;
    Ok(())
}
