//! Sweet Veil: neither its holder nor its allies can fall asleep, or be made drowsy by
//! Yawn.
//!
//! Showdown's `onAllySetStatus` and `onAllyTryAddVolatile`, which run for the holder
//! too: each refuses quietly, always saying
//! `-block|p2a: Snorlax|ability: Sweet Veil|[of] p2b: Slurpuff` (`status_guards.rs`).
//! Mold Breaker would get past it, but no ability that does is ported.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::status_guards::{Attempt, Guard, Refusal};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    ally_stop_starting: Some(Guard {
        refuses: |_, _, attempt| attempt.sleep_or_yawn(),
        refuse,
    }),
    ..Hooks::NONE
};

fn refuse(battle: &mut Battle<'_>, holder: PokemonId, attempt: &Attempt) -> Refusal {
    let sweet_veil = Effect::Ability(AbilityId::new("sweetveil").expect("an ability"));
    let of = Arg::Tag(
        Tag::Of,
        Some(Box::new(Arg::Pokemon(battle.pokemon_ref(holder)))),
    );
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(attempt.target)),
        Arg::Effect(sweet_veil),
        of,
    ];
    battle.add(LineKind::Block, args);
    Refusal::Quiet
}
