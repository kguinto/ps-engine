//! Oblivious: its holder can't be taunted or infatuated, and Intimidate doesn't lower
//! its Attack.
//!
//! Taunt, Attract and Captivate do nothing to its holder: `-immune|p1a: Slowbro|[from]
//! ability: Oblivious`, and the move goes no further at it (Showdown's `onTryHit`, run by
//! the event runner, `try_hit.rs`). Infatuation from anything else, such as Cute Charm,
//! doesn't start on its holder, silently (`onImmunity`, `status_immunity.rs`). A holder
//! that's infatuated or taunted anyway, as when it gains the ability, is cured at the
//! next check for waiting effects (`onUpdate`): `-activate|p1a: Slowbro|ability:
//! Oblivious`, then infatuation's own `-end|p1a: Slowbro|Attract|[silent]` and
//! `-end|p1a: Slowbro|move: Attract|[from] ability: Oblivious`, then the same for Taunt,
//! whose own end line is all it says. Intimidate's drop is taken out and the ability
//! says so (`blocks_intimidate`).

use crate::conditions::At;
use crate::effects::{Hook, Hooks, TryBoost};
use crate::status_immunity::{Immunity, ImmunityTo};
use crate::try_hit::TryHit;
use crate::{AbilityId, Arg, Effect, LineKind, MoveId};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).volatiles().contains("attract") {
                battle.add_activate(holder, Arg::Effect(oblivious()));
                battle.end_condition(At::Volatile(holder, "attract"));
                let attract = Effect::Move(MoveId::new("attract").expect("a move"));
                let args = vec![
                    battle.pokemon_arg(holder),
                    Arg::Effect(attract),
                    Arg::from_effect(oblivious()),
                ];
                battle.add(LineKind::VolatileEnd, args);
            }
            if battle.state.pokemon(holder).volatiles().contains("taunt") {
                battle.add_activate(holder, Arg::Effect(oblivious()));
                battle.end_condition(At::Volatile(holder, "taunt"));
            }
            Ok(())
        },
    }),
    immunity: Some(Immunity {
        priority: 0,
        run: |_, _, _, to| to == ImmunityTo::Attract,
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
