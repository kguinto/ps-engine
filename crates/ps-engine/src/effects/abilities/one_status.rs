//! Not an ability: what the abilities that keep one status off their holder share, such
//! as Limber against paralysis and Insomnia against sleep.
//!
//! Each refuses its status (Showdown's `onSetStatus`, run through the event runner,
//! `status_guards.rs`), saying `-immune|p2a: Persian|[from] ability: Limber` only when
//! the cause names a status, as a status move such as Thunder Wave does, and refusing
//! loudly. A holder that has the status anyway, as one that gained the ability while
//! paralyzed would, is cured at the next check for waiting effects (`onUpdate`):
//! `-activate|p2a: Persian|ability: Limber`, then its cure. Those that keep sleep off
//! also refuse Yawn's drowsiness (`onTryAddVolatile`), always saying so, and quietly.

use crate::battle::Battle;
use crate::status_guards::{Attempt, Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StatusId};

/// The ability's `onSetStatus`: refuses a status that `keeps_off` says it keeps off.
pub(super) fn refuse(
    battle: &mut Battle<'_>,
    attempt: &Attempt,
    ability: &'static str,
    keeps_off: fn(StatusId) -> bool,
) -> Option<Refusal> {
    let Starting::Status(status) = attempt.what else {
        return None;
    };
    if !keeps_off(status) {
        return None;
    }
    if attempt.named.is_some() {
        say_immune(battle, attempt.target, ability);
    }
    Some(Refusal::Loud)
}

/// The ability's `onUpdate`: cures its holder of a status that `keeps_off` says it keeps
/// off.
pub(super) fn cure(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    ability: &'static str,
    keeps_off: fn(StatusId) -> bool,
) {
    if battle.state.pokemon(holder).status().is_some_and(keeps_off) {
        battle.add_activate(holder, Arg::Effect(effect(ability)));
        battle.cure_status(holder);
    }
}

/// Refuses Yawn's drowsiness quietly, always saying so, as Insomnia and Vital Spirit do
/// (`onTryAddVolatile`).
pub(super) fn refuse_yawn(
    battle: &mut Battle<'_>,
    attempt: &Attempt,
    ability: &'static str,
) -> Option<Refusal> {
    if attempt.what != Starting::Volatile("yawn") {
        return None;
    }
    say_immune(battle, attempt.target, ability);
    Some(Refusal::Quiet)
}

/// `-immune|p2a: Snorlax|[from] ability: Vital Spirit`, as these abilities, and those
/// that keep Yawn's drowsiness off too, say they kept something off.
pub(super) fn say_immune(battle: &mut Battle<'_>, target: PokemonId, ability: &'static str) {
    let from = Arg::from_effect(effect(ability));
    let args = vec![battle.pokemon_arg(target), from];
    battle.add(LineKind::Immune, args);
}

fn effect(ability: &'static str) -> Effect {
    Effect::Ability(AbilityId::new(ability).expect("an ability"))
}
