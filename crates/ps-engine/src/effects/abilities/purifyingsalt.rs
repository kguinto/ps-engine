//! Purifying Salt: keeps its holder from any status and from Yawn's drowsiness, and
//! halves the attacking stat of a Ghost move used on it.
//!
//! It refuses every status (Showdown's `onSetStatus`, `status_guards.rs`), saying
//! `-immune|p2a: Garganacl|[from] ability: Purifying Salt` only when a status move such
//! as Thunder Wave tried, and refusing loudly; a side effect such as Nuzzle's is refused
//! with nothing said. It refuses Yawn's drowsiness (`onTryAddVolatile`), always saying
//! so, and quietly. The stat is its `onSourceModifyAtk` and `onSourceModifySpA`, at
//! priorities 6 and 5 (`damage/stats.rs`). Mold Breaker ignores all of it.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::{Hooks, ModifierResult, ModifyStat};
use crate::set_status::move_status;
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    set_status: Some(|battle, _, attempt| {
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
    source_modify_atk: Some(ModifyStat {
        priority: 6,
        run: weaken,
    }),
    source_modify_spa: Some(ModifyStat {
        priority: 5,
        run: weaken,
    }),
    ..Hooks::NONE
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "every handler in a calculation can stop the battle"
)]
fn weaken(_: &Battle<'_>, _: PokemonId, hit: &Hit<'_>) -> ModifierResult {
    Ok((hit.kind() == Some(TypeName::Ghost)).then_some(Modifier::HALF))
}

/// `-immune|p2a: Garganacl|[from] ability: Purifying Salt`.
fn say_immune(battle: &mut Battle<'_>, target: PokemonId) {
    let salt = Effect::Ability(AbilityId::new("purifyingsalt").expect("an ability"));
    let args = vec![battle.pokemon_arg(target), Arg::from_effect(salt)];
    battle.add(LineKind::Immune, args);
}
