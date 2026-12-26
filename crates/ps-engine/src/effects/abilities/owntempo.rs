//! Own Tempo: its holder can't be confused, and Intimidate doesn't lower its Attack.
//!
//! Confusion doesn't start on its holder, silently (Showdown's `onTryAddVolatile`, run by
//! the event runner, `status_guards.rs`). A holder that's confused anyway is cured at the
//! next check for waiting effects (`onUpdate`): `-activate|p1a: Mudsdale|ability: Own
//! Tempo`, then `-end|p1a: Mudsdale|confusion` as the confusion ends. Intimidate's drop is
//! taken out and the ability says so (`blocks_intimidate`).
//!
//! When a move whose own data confuses, such as Confuse Ray or Flatter, hits its holder,
//! it says `-immune|p1a: Mudsdale|confusion|[from] ability: Own Tempo` once the move has
//! done the rest of what it does (Showdown's `onHit`, `status_move.rs`). An attack's
//! confusion is a side effect, which Own Tempo refuses silently.

use crate::conditions::At;
use crate::effects::{Hook, Hooks, TryBoost};
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle
                .state
                .pokemon(holder)
                .volatiles()
                .contains("confusion")
            {
                battle.add_activate(holder, Arg::Effect(own_tempo()));
                battle.end_condition(At::Volatile(holder, "confusion"));
            }
            Ok(())
        },
    }),
    try_add_volatile: Some(|_, _, attempt| {
        Ok((attempt.what == Starting::Volatile("confusion")).then_some(Refusal::Quiet))
    }),
    hit: Some(|battle, holder, hit, _| {
        if hit.usable.data.volatile_status.as_deref() == Some("confusion") {
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Text("confusion".into()),
                Arg::from_effect(own_tempo()),
            ];
            battle.add(LineKind::Immune, args);
        }
        Ok(())
    }),
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::stat_drops::blocks_intimidate(battle, holder, attempt, "owntempo");
            Ok(())
        },
    }),
    ..Hooks::NONE
};

fn own_tempo() -> Effect {
    Effect::Ability(AbilityId::new("owntempo").expect("an ability"))
}
