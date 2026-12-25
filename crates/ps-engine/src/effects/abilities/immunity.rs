//! Immunity: its holder can't be poisoned, badly or not.
//!
//! It refuses poison and toxic poison (Showdown's `onSetStatus`), saying
//! `-immune|p1a: Zangoose|[from] ability: Immunity` only when a status move such as
//! Toxic tried, and refusing loudly. A holder that's poisoned anyway, as one hit while a
//! move with Mold Breaker ignored its ability would be, is cured at the next check for
//! waiting effects (`onUpdate`): `-activate|p1a: Zangoose|ability: Immunity`, then its
//! cure. Its `onSetStatus` runs through the event runner (`status_guards.rs`).

use crate::effects::{Hook, Hooks};
use crate::set_status::move_status;
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if poison(battle.state.pokemon(holder).status()) {
                battle.add_activate(holder, Arg::Effect(immunity()));
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| {
        if !matches!(attempt.what, Starting::Status(status) if poison(Some(status))) {
            return Ok(None);
        }
        if move_status(battle, attempt.effect).is_some() {
            let from = Arg::from_effect(immunity());
            let args = vec![battle.pokemon_arg(attempt.target), from];
            battle.add(LineKind::Immune, args);
        }
        Ok(Some(Refusal::Loud))
    }),
    ..Hooks::NONE
};

fn poison(status: Option<StatusId>) -> bool {
    matches!(status, Some(StatusId::Psn | StatusId::Tox))
}

fn immunity() -> Effect {
    Effect::Ability(AbilityId::new("immunity").expect("an ability"))
}
