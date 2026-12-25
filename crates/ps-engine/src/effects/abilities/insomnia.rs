//! Insomnia: its holder can't fall asleep, or be made drowsy by Yawn.
//!
//! It refuses sleep (Showdown's `onSetStatus`), saying
//! `-immune|p2a: Snorlax|[from] ability: Insomnia` only when a status move such as Spore
//! tried, and refusing loudly. It refuses Yawn's drowsiness (`onTryAddVolatile`),
//! always saying so, and quietly. Both run through the event runner
//! (`status_guards.rs`). A holder that's asleep anyway, as one that gained the ability
//! while asleep would be, wakes at the next check for waiting effects (`onUpdate`):
//! `-activate|p2a: Snorlax|ability: Insomnia`, then its cure. Rest checks for it itself (`moves/rest.rs`).
//!
//! Mold Breaker would get past it, but no ability that does is ported.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::set_status::move_status;
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).status() == Some(StatusId::Slp) {
                battle.add_activate(holder, Arg::Effect(insomnia()));
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| {
        if attempt.what != Starting::Status(StatusId::Slp) {
            return Ok(None);
        }
        if move_status(battle, attempt.effect).is_some() {
            say_immune(battle, attempt.target);
        }
        Ok(Some(Refusal::Loud))
    }),
    try_add_volatile: Some(|battle, _, attempt| {
        if attempt.what != Starting::Volatile("yawn") {
            return Ok(None);
        }
        say_immune(battle, attempt.target);
        Ok(Some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};

fn insomnia() -> Effect {
    Effect::Ability(AbilityId::new("insomnia").expect("an ability"))
}

/// `-immune|p2a: Snorlax|[from] ability: Insomnia`.
fn say_immune(battle: &mut Battle<'_>, target: PokemonId) {
    let from = Arg::from_effect(insomnia());
    let args = vec![battle.pokemon_arg(target), from];
    battle.add(LineKind::Immune, args);
}
