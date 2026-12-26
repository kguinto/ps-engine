//! Fell Stinger: an attack that raises its user's Attack by three stages if it knocks
//! out its target.
//!
//! Its `onAfterMoveSecondarySelf` (`after_move_secondary_self.rs`), once the attack is
//! done, raises the user's Attack if the target it was aimed at has no HP left, as the
//! move's own change: `-boost|p1a: Vespiquen|atk|3`. The move has no side effects, so
//! Sheer Force doesn't take the event away.

use crate::after_move_secondary_self::AfterMoveSecondarySelf;
use crate::effects::Hooks;
use crate::{BoostStat, Effect, MoveId};

/// What the move does once it has been used.
pub(crate) const EVENTS: Hooks = Hooks {
    after_move_secondary_self: Some(AfterMoveSecondarySelf {
        priority: 0,
        run: |battle, user, used| {
            if battle.state.pokemon(used.target).hp() > 0 {
                return Ok(());
            }
            let fell_stinger = Effect::Move(MoveId::new("fellstinger").expect("a move"));
            battle.boost(
                user,
                &[(BoostStat::Atk, 3)],
                Some(user),
                fell_stinger,
                false,
            )?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
