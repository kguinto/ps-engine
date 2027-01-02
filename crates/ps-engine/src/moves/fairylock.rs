//! Fairy Lock: no Pokémon can switch out next turn.
//!
//! It's a condition on the whole field, which fails if it's there already, and says so
//! as it starts (`-fieldactivate|move: Fairy Lock`). It lasts 2 turns, this one included,
//! and counts down at the end of the turn with no order of its own, so last, with its
//! sub-order 5 (`end_of_turn.rs`). It ends without a word. While it's there, as each turn
//! starts, it traps every Pokémon openly (Showdown's `onTrapPokemon`, in the
//! `TrapPokemon` event, `trap_pokemon.rs`), unless it's a Ghost type, which can't be
//! trapped, or holds a Shed Shell, which frees it afterwards
//! (`effects/items/shedshell.rs`). So in practice it traps for the turn after the one it
//! was used in: a switch is refused (`turn_choice.rs`). It doesn't stop a move such as
//! U-turn or Roar switching a Pokémon out.

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{ConditionHooks, ConditionKind, ConditionResidual, PseudoWeather};
use crate::effects::{Hooks, Trap};
use crate::moves::HitOutcome;
use crate::{Arg, LineKind};

/// How many turns it lasts.
const TURNS: u8 = 2;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, _| {
        let condition = PseudoWeather::FairyLock;
        if battle.state.field().has(condition) {
            return Ok(HitOutcome::Failed);
        }
        battle.start_pseudo_weather(condition, Some(TURNS));
        battle.add(
            LineKind::FieldActivate,
            vec![Arg::Effect(condition.effect())],
        );
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond trapping: it counts down at the end of the turn, last.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: None,
        sub_order: 5,
        run: None,
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What Fairy Lock does at the moments the event runner runs: as each turn starts, it
/// traps every Pokémon openly.
pub(crate) const EVENTS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: 0,
        run: |battle, _, pokemon, traps| traps.try_trap(battle, pokemon, false),
    }),
    ..Hooks::NONE
};
