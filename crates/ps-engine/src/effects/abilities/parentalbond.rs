//! Parental Bond: its holder's attacks that hit one Pokémon once hit twice, the second
//! time at a quarter of the damage.
//!
//! Showdown's `onPrepareHit`, at priority 0, run by the event runner as the move gets
//! ready to hit (`prepare_hit.rs`), makes the move hit twice, as if it were a multi-hit
//! move, unless it's a status move, already hits more than once, hits more than one
//! Pokémon, is a one-hit knockout move, charges first, strikes later, or is flagged
//! `noparentalbond`. Showdown also leaves out Z-Moves and Max Moves, which Champions
//! doesn't have. The second hit's damage is cut where a spread move's would be
//! (Champions' `modifyDamage`, `damage.rs`). The hit count is said only if it hit twice
//! (`attack.rs`). Its own `onSourceModifySecondaries` is only for Secret Power, which
//! isn't in Champions.

use ps_data::{MoveCategory, MoveFlag};

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::moves::Usable;
use crate::prepare_hit::PrepareHit;
use crate::trace::Bearer;
use crate::{PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    prepare_hit: Some(PrepareHit {
        priority: 0,
        run: hit_twice,
    }),
    ..Hooks::NONE
};

/// Makes the move hit twice, if it can.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn hit_twice(
    _: &mut Battle<'_>,
    _: Bearer,
    _: PokemonId,
    usable: &mut Usable,
    spread: bool,
) -> Result<(), StepError> {
    let data = usable.data;
    let flags = [
        MoveFlag::Noparentalbond,
        MoveFlag::Charge,
        MoveFlag::Futuremove,
    ];
    if data.category != MoveCategory::Status
        && data.multihit.is_none()
        && !flags.iter().any(|flag| data.flags.contains(flag))
        && !spread
        && data.ohko.is_none()
    {
        usable.parental_bond = true;
    }
    Ok(())
}
