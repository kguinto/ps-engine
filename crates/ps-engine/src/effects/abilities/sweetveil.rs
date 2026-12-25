//! Sweet Veil: neither its holder nor its allies can fall asleep, or be made drowsy by
//! Yawn.
//!
//! Showdown's `onAllySetStatus` and `onAllyTryAddVolatile`, which run for the holder
//! too, run by the event runner: each refuses quietly, always saying
//! `-block|p2a: Snorlax|ability: Sweet Veil|[of] p2b: Slurpuff` (`status_guards.rs`).
//! Mold Breaker would get past it, but no ability that does is ported.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::status_guards::{Attempt, Refusal, Starting};
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, LineKind, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    ally_set_status: Some(|battle, holder, attempt| {
        Ok((attempt.what == Starting::Status(StatusId::Slp))
            .then(|| refuse(battle, holder, attempt)))
    }),
    ally_try_add_volatile: Some(|battle, holder, attempt| {
        Ok((attempt.what == Starting::Volatile("yawn")).then(|| refuse(battle, holder, attempt)))
    }),
    ..Hooks::NONE
};

/// Refuses quietly, saying so.
fn refuse(battle: &mut Battle<'_>, holder: Bearer, attempt: &Attempt) -> Refusal {
    let holder = holder.pokemon().expect("an ability is held by a Pokémon");
    let sweet_veil = Effect::Ability(AbilityId::new("sweetveil").expect("an ability"));
    let of = Arg::of(battle.pokemon_arg(holder));
    let args = vec![
        battle.pokemon_arg(attempt.target),
        Arg::Effect(sweet_veil),
        of,
    ];
    battle.add(LineKind::Block, args);
    Refusal::Quiet
}
