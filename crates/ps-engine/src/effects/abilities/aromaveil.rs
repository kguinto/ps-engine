//! Aroma Veil: its holder and its allies can't be taunted, tormented, disabled,
//! encored, infatuated or blocked from healing.
//!
//! Those conditions don't start on its holder or an ally on the field, quietly
//! (Showdown's `onAllyTryAddVolatile`, run by the event runner, `status_guards.rs`).
//! When a move tried, it says so, naming its holder: `-block|p2b: Florges|ability:
//! Aroma Veil|[of] p2a: Aromatisse`; for anything else, such as Cute Charm, it says
//! nothing. Of those conditions, Encore's and Heal Block's aren't ported; the moves that
//! would start them stop the battle first.

use crate::effects::Hooks;
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind};

/// The conditions it keeps off, by Showdown's id.
const KEPT_OFF: [&str; 6] = [
    "attract",
    "disable",
    "encore",
    "healblock",
    "taunt",
    "torment",
];

pub(super) const HOOKS: Hooks = Hooks {
    ally_try_add_volatile: Some(|battle, holder, attempt| {
        let Starting::Volatile(id) = attempt.what else {
            return Ok(None);
        };
        if !KEPT_OFF.contains(&id) {
            return Ok(None);
        }
        if let Effect::Move(_) = attempt.effect {
            let holder = holder.pokemon().expect("an ability is held by a Pokémon");
            let ability = Effect::Ability(AbilityId::new("aromaveil").expect("an ability"));
            let of = battle.pokemon_arg(holder);
            let args = vec![
                battle.pokemon_arg(attempt.target),
                Arg::Effect(ability),
                Arg::of(of),
            ];
            battle.add(LineKind::Block, args);
        }
        Ok(Some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};
