//! Moxie: raises its holder's Attack when its move makes a Pokémon faint.
//!
//! Showdown's `onSourceAfterFaint`, run once the faint queue is resolved
//! (`after_faint.rs`), raises Attack by how many Pokémon were in the queue, if a move
//! made the last of them faint: `-ability|p1a: Krookodile|Moxie|boost`, then
//! `-boost|p1a: Krookodile|atk|1`. At +6 already it says nothing (`stat_changes.rs`). A
//! faint by recoil, by Rocky Helmet or at the end of the turn isn't a move's, and the
//! holder's own Explosion leaves it without HP to gain anything.

use crate::effects::Hooks;
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    source_after_faint: Some(|battle, holder, length, by_move| {
        if !by_move {
            return Ok(());
        }
        let moxie = Effect::Ability(AbilityId::new("moxie").expect("an ability"));
        // A queue holds at most four, so it fits a stage.
        let raise = i8::try_from(length).expect("a short queue");
        battle.boost(
            holder,
            &[(BoostStat::Atk, raise)],
            Some(holder),
            moxie,
            false,
        )?;
        Ok(())
    }),
    ..Hooks::NONE
};
