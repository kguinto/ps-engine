//! Oblivious: its holder can't be taunted or infatuated, and Intimidate doesn't lower
//! its Attack.
//!
//! Taunt, Attract and Captivate do nothing to its holder: `-immune|p1a: Slowbro|[from]
//! ability: Oblivious`, and the move goes no further at it (Showdown's `onTryHit`, run by
//! the event runner, `try_hit.rs`). A holder that's taunted anyway is cured at the next
//! check for waiting effects (`onUpdate`): `-activate|p1a: Slowbro|ability: Oblivious`,
//! then Taunt's own end line. Intimidate's drop is taken out and the ability says so
//! (`blocks_intimidate`).
//!
//! Its handlers for infatuation, Showdown's `attract` condition, have nothing to do: the
//! cure at `onUpdate`, and its immunity to it (`onImmunity`), which Attract and Cute
//! Charm ask. Neither is ported, so nothing can infatuate a Pokémon, and Attract and
//! Captivate stop the battle before they reach their target.

use crate::conditions::At;
use crate::effects::{Hook, Hooks, TryBoost};
use crate::try_hit::TryHit;
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).volatiles().contains("taunt") {
                battle.add_activate(holder, Arg::Effect(oblivious()));
                battle.end_condition(At::Volatile(holder, "taunt"));
            }
            Ok(())
        },
    }),
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            if !["attract", "captivate", "taunt"].contains(&at.usable.id.as_str()) {
                return Ok(true);
            }
            let args = vec![battle.pokemon_arg(at.target), Arg::from_effect(oblivious())];
            battle.add(LineKind::Immune, args);
            Ok(false)
        },
    }),
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::stat_drops::blocks_intimidate(battle, holder, attempt, "oblivious");
            Ok(())
        },
    }),
    ..Hooks::NONE
};

fn oblivious() -> Effect {
    Effect::Ability(AbilityId::new("oblivious").expect("an ability"))
}
