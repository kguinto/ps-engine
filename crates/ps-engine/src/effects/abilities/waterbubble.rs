//! Water Bubble: doubles its holder's attacking stat for Water moves, halves the
//! attacking stat of a Fire move used on it, and keeps it from being burned.
//!
//! The stats are Showdown's `onModifyAtk` and `onModifySpA`, at priority 0, and
//! `onSourceModifyAtk` and `onSourceModifySpA`, at priority 5 (`damage/stats.rs`). It
//! refuses a burn (`onSetStatus`, `status_guards.rs`), saying
//! `-immune|p2a: Araquanid|[from] ability: Water Bubble` only when a status move such
//! as Will-O-Wisp tried, and refusing loudly. A holder that's burned anyway, as one that
//! gained the ability while burned would be, is cured at the next check for waiting
//! effects (`onUpdate`): `-activate|p2a: Araquanid|ability: Water Bubble`, then its
//! cure. Mold Breaker ignores all but the boost to its holder's own moves.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::{Hook, Hooks, ModifierResult, ModifyStat};
use crate::set_status::move_status;
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StatusId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(BOOST),
    modify_spa: Some(BOOST),
    source_modify_atk: Some(WEAKEN),
    source_modify_spa: Some(WEAKEN),
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).status() == Some(StatusId::Brn) {
                battle.add_activate(holder, Arg::Effect(water_bubble()));
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| {
        if attempt.what != Starting::Status(StatusId::Brn) {
            return Ok(None);
        }
        if move_status(battle, attempt.effect).is_some() {
            let from = Arg::from_effect(water_bubble());
            let args = vec![battle.pokemon_arg(attempt.target), from];
            battle.add(LineKind::Immune, args);
        }
        Ok(Some(Refusal::Loud))
    }),
    ..Hooks::NONE
};

const BOOST: ModifyStat = ModifyStat {
    priority: 0,
    run: |_, _, hit| Ok((hit.kind() == Some(TypeName::Water)).then_some(Modifier::DOUBLE)),
};

const WEAKEN: ModifyStat = ModifyStat {
    priority: 5,
    run: weaken,
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "every handler in a calculation can stop the battle"
)]
fn weaken(_: &Battle<'_>, _: PokemonId, hit: &Hit<'_>) -> ModifierResult {
    Ok((hit.kind() == Some(TypeName::Fire)).then_some(Modifier::HALF))
}

fn water_bubble() -> Effect {
    Effect::Ability(AbilityId::new("waterbubble").expect("an ability"))
}
