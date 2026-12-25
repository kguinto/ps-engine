//! Fickle Beam: three times in ten, twice as strong, saying so.
//!
//! Its own `onBasePower` rolls for it, sorted with the user's other handlers in the
//! `BasePower` event (`damage/base_power.rs`), so once for each target it hits, after
//! the critical hit is rolled. The roll is named after the hit, as
//! `t3:p1a:ficklebeam:p2a:double-power`. When it comes up, the move's line gets
//! Showdown's other animation, and `-activate` says so.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};
use crate::{Arg, Effect, Question, Tag};

/// Its own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| {
            let name = hit.roll(battle, Question::DoublePower);
            if !battle.dice.chance(name, 3, 10)? {
                return Ok(None);
            }
            let anim = Arg::Text("Fickle Beam All Out".into());
            battle.attr_last_move(Tag::Anim, Some(anim))?;
            battle.add_activate(hit.user, Arg::Effect(Effect::Move(hit.usable.id)));
            Ok(Some(Modifier::DOUBLE))
        },
    }),
    ..Hooks::NONE
};
