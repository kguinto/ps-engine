//! Immunity: its holder can't be poisoned, badly or not.
//!
//! It refuses poison and toxic poison (Showdown's `onSetStatus`), saying
//! `-immune|p1a: Zangoose|[from] ability: Immunity` only when a status move such as
//! Toxic tried, and refusing loudly. A holder that's poisoned anyway, as one hit while a
//! move with Mold Breaker ignored its ability would be, is cured at the next check for
//! waiting effects (`onUpdate`): `-activate|p1a: Zangoose|ability: Immunity`, then its
//! cure. Side effects that poison check for it themselves, so as not to roll
//! (`side_effects.rs`).

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::set_status::move_status;
use crate::status_guards::{Attempt, Guard, Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StatusId, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if poison(battle.state.pokemon(holder).status()) {
                let args = vec![
                    Arg::Pokemon(battle.pokemon_ref(holder)),
                    Arg::Effect(immunity()),
                ];
                battle.add(LineKind::Activate, args);
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    stop_starting: Some(Guard {
        refuses: |_, _, attempt| match attempt.what {
            Starting::Status(status) => poison(Some(status)),
            Starting::Volatile(_) => false,
        },
        refuse,
    }),
    ..Hooks::NONE
};

fn poison(status: Option<StatusId>) -> bool {
    matches!(status, Some(StatusId::Psn | StatusId::Tox))
}

fn immunity() -> Effect {
    Effect::Ability(AbilityId::new("immunity").expect("an ability"))
}

fn refuse(battle: &mut Battle<'_>, holder: PokemonId, attempt: &Attempt) -> Refusal {
    if move_status(battle, attempt.effect).is_some() {
        let from = Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(immunity()))));
        let args = vec![Arg::Pokemon(battle.pokemon_ref(holder)), from];
        battle.add(LineKind::Immune, args);
    }
    Refusal::Loud
}
