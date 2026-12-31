//! Heal Block's condition (`healblock`): its holder can't heal, nor use moves that heal.
//! The move Heal Block isn't in Champions, but Psychic Noise's side effect starts the
//! condition (`side_effects.rs`).
//!
//! It starts as Showdown's `addVolatile` does: not on a Pokémon with no HP left, and
//! effects that keep conditions off are asked first, as Aroma Veil (`status_guards.rs`).
//! Then it says `-start|p2a: Snorlax|move: Heal Block`. It lasts 2 turns from Psychic
//! Noise, counting the one it starts in, and counts down at the end of the turn, in step
//! 20 (`end_of_turn.rs`), saying `-end|p2a: Snorlax|move: Heal Block` when it runs out.
//! Psychic Noise hitting its holder again changes nothing, and says nothing: Showdown's
//! `onRestart` returns at once for it. Showdown gives Heal Block from a holder of
//! Persistent 7 turns, which no Champions Pokémon has.
//!
//! While it's there:
//!
//! - as each turn starts, moves that heal (the `heal` flag) are disabled: Showdown's
//!   `onDisableMove` (`disable_move.rs`);
//! - one chosen anyway is stopped as its holder goes to use it,
//!   `cant|p2a: Snorlax|move: Heal Block|Recover`: `onBeforeMove`, at priority 6
//!   (`move_checks.rs`); and one that another move calls, as Sleep Talk does, is stopped
//!   the same way before its `move` line: `onModifyMove` (`modify_move.rs`);
//! - nothing heals its holder: its `onTryHeal` lets nothing through (`try_heal.rs`), so
//!   draining, Leftovers, a berry and a move that heals it all do nothing. Showdown's
//!   Regenerator heals without asking, so it isn't stopped. Pollen Puff, which asks it
//!   with a line of its own, is in `moves/pollenpuff.rs`.
//!
//! It also holds the state struct [`HealBlock`], which the matching variant of
//! [`Volatile`] wraps.

use ps_data::MoveFlag;
use serde::{Deserialize, Serialize};

use super::{ConditionHooks, ConditionResidual, Volatile};
use crate::Visibility;
use crate::battle::Battle;
use crate::disable_move::disable_each;
use crate::effects::{Hooks, TryHeal};
use crate::modify_move::ModifyMove;
use crate::move_checks::BeforeMove;
use crate::trace::Bearer;
use crate::try_heal::HealChange;
use crate::{Arg, ConditionId, Effect, LineKind, MoveId, PokemonId, StepError};

/// Its id, which Showdown names the condition by.
pub(crate) const ID: &str = "healblock";

/// The condition, as the log names it: `move: Heal Block`.
pub(crate) fn effect() -> Effect {
    Effect::Condition(ConditionId::new(ID).expect("Heal Block's condition"))
}

/// How long Psychic Noise's lasts.
const TURNS: u8 = 2;

/// Starts the condition on `target` from `source`'s move `by`, as Psychic Noise's side
/// effect does, unless it's there already, `target` has no HP left, or an effect refuses
/// it.
///
/// # Errors
///
/// If an effect that may refuse it returns one, or a roll for their order can't be made.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
    by: MoveId,
) -> Result<(), StepError> {
    if battle.state.pokemon(target).hp() == 0 || has(battle, target) {
        return Ok(());
    }
    if battle
        .volatile_refused(target, ID, source, Effect::Move(by))?
        .is_some()
    {
        return Ok(());
    }
    battle.start_volatile(target, Volatile::HealBlock(HealBlock {}), Some(TURNS));
    battle.add_start(target, Arg::Effect(effect()));
    Ok(())
}

/// What the condition does at the moments the event runner runs.
pub(crate) const EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        let battle = &*battle;
        disable_each(battle, pokemon, disabled, |id| heals(battle, id));
        Ok(())
    }),
    before_move: Some(BeforeMove {
        priority: 6,
        run: |battle, _, user, id| Ok(!stops(battle, user, id)),
    }),
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, user, _, usable| Ok(!stops(battle, user, usable.id)),
    }),
    try_heal: Some(TryHeal {
        priority: 0,
        run: |_, _, _| Ok(Some(HealChange::Nothing)),
    }),
    ..Hooks::NONE
};

/// What the condition does beyond that: it counts down at the end of the turn, and says
/// so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(20),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: Some(end),
    no_copy: false,
    visibility: Visibility::Log,
};

fn end(battle: &mut Battle<'_>, bearer: Bearer, effect: Effect) {
    if let Bearer::Pokemon(holder) = bearer {
        let args = vec![battle.pokemon_arg(holder), Arg::Effect(effect)];
        battle.add(LineKind::VolatileEnd, args);
    }
}

/// Whether a Pokémon has the condition.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<HealBlock>()
        .is_some()
}

/// Whether a move heals, as the condition counts it.
fn heals(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Heal)
}

/// Stops a move that heals as its holder goes to use it, and says so.
fn stops(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !heals(battle, id) {
        return false;
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(effect()),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    true
}

/// Heal Block's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HealBlock {}
