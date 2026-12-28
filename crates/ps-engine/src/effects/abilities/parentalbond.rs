//! Parental Bond: its holder's attacks that hit one Pokémon once hit twice, the second
//! time at a quarter of the damage.
//!
//! Showdown's `onPrepareHit`, at priority 0, run by the event runner as the move gets
//! ready to hit (`prepare_hit.rs`), makes the move hit twice, as if it were a multi-hit
//! move, unless it's a status move, is already a multi-hit move (by its data, or as Beat
//! Up's `onModifyMove` makes it, even for one hit), hits more than one Pokémon, is a
//! one-hit knockout move, charges first, strikes later, or is flagged `noparentalbond`.
//! Showdown also leaves out Z-Moves and Max Moves, which Champions doesn't have. The
//! second hit's damage is cut where a spread move's would be (Champions'
//! `modifyDamage`, `damage.rs`). The hit count is said only if it hit twice
//! (`attack.rs`). Its own `onSourceModifySecondaries`, run by the event runner as the
//! side effects are about to be rolled (`side_effects.rs`), changes only Secret Power's,
//! which isn't in Champions, so it does nothing here; but it's there to tie with the
//! target's Shield Dust, as Showdown's is.

use ps_data::{MoveCategory, MoveFlag};

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::moves::Usable;
use crate::prepare_hit::PrepareHit;
use crate::trace::Bearer;
use crate::{PatchId, PokemonId, StepError};

/// The first patch whose Showdown leaves one-hit knockout moves out.
const OHKO_LEFT_OUT_FROM: PatchId = PatchId {
    year: 2026,
    month: 12,
    day: 2,
};

pub(super) const HOOKS: Hooks = Hooks {
    prepare_hit: Some(PrepareHit {
        priority: 0,
        run: hit_twice,
    }),
    source_modify_secondaries: Some(|_, _, hit, _| {
        // Unreachable in Champions: Secret Power isn't among ps-data's moves for any patch.
        if hit.usable.id.as_str() == "secretpower" {
            return Err(StepError::Unported(
                "ability: Parental Bond's change to Secret Power's side effects".into(),
            ));
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// Makes the move hit twice, if it can.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn hit_twice(
    battle: &mut Battle<'_>,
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
        && usable.multihit.is_none()
        && !flags.iter().any(|flag| data.flags.contains(flag))
        && !spread
        && (data.ohko.is_none() || battle.state.patch() < OHKO_LEFT_OUT_FROM)
    {
        usable.parental_bond = true;
    }
    Ok(())
}
