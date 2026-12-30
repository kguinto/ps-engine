//! Slow Start: halves its holder's Attack and Speed for its first five ends of turn on
//! the field.
//!
//! As its holder comes in it says so, `-start`, and sets its counter to 5, kept in the
//! ability's state ([`CurrentAbilityState::SlowStart`]), as Showdown keeps it in
//! `effectState` rather than in a condition. Each end of turn after the one its holder
//! came in (Showdown's `onResidual` at order 28, sub-order 2, which checks `activeTurns`)
//! takes one off, and the end that reaches 0 says so, `-end`, and leaves no state. While
//! it's above 0, the holder's Attack is halved at priority 5 (`onModifyAtk`) and its
//! Speed too (`onModifySpe`, `speed.rs`).
//!
//! As it ends early, because its holder faints or takes another ability, it says so
//! silently, `-end` with `[silent]` (`onEnd`, `ability_end.rs`). Switching out ends it
//! with nothing said, and its holder starts counting again from 5 when it comes back,
//! with fresh state.

use crate::ability_end::Ending;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{Hook, Hooks, ModifyStat, Residual};
use crate::speed::ModifySpe;
use crate::{AbilityId, Arg, CurrentAbilityState, Effect, LineKind, PokemonId, Tag};

/// How many ends of turn it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            battle.add_start(holder, Arg::Effect(slow_start()));
            battle
                .write_ability_state(holder, CurrentAbilityState::SlowStart { turns_left: TURNS });
            Ok(())
        },
    }),
    residual: Some(Residual {
        order: 28,
        sub_order: 2,
        run: |battle, holder| {
            let counter = turns_left(battle, holder);
            if battle.state.pokemon(holder).active_turns() == 0 || counter == 0 {
                return Ok(());
            }
            let to = match counter - 1 {
                0 => CurrentAbilityState::None,
                turns_left => CurrentAbilityState::SlowStart { turns_left },
            };
            battle.write_ability_state(holder, to);
            if counter == 1 {
                let args = vec![battle.pokemon_arg(holder), Arg::BareEffect(slow_start())];
                battle.add(LineKind::VolatileEnd, args);
            }
            Ok(())
        },
    }),
    modify_atk: Some(ModifyStat {
        priority: 5,
        run: |battle, holder, _| Ok(slowed(battle, holder).then_some(Modifier::HALF)),
    }),
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, holder, speed| {
            if slowed(battle, holder) {
                speed.chain(Modifier::HALF);
            }
        },
    }),
    end: Some(|battle, holder, ending| {
        if ending == Ending::CalledBack || !slowed(battle, holder) {
            return Ok(());
        }
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::BareEffect(slow_start()),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileEnd, args);
        Ok(())
    }),
    ..Hooks::NONE
};

/// Whether it's still halving its holder's Attack and Speed.
fn slowed(battle: &Battle<'_>, holder: PokemonId) -> bool {
    turns_left(battle, holder) > 0
}

/// How many more ends of turn it halves its holder's Attack and Speed for: 0 once it has
/// worn off.
fn turns_left(battle: &Battle<'_>, holder: PokemonId) -> u8 {
    match battle.state.pokemon(holder).ability_state {
        CurrentAbilityState::SlowStart { turns_left } => turns_left,
        _ => 0,
    }
}

fn slow_start() -> Effect {
    Effect::Ability(AbilityId::new("slowstart").expect("an ability"))
}
