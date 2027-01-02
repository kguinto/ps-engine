//! Taunt: its target can't use status moves for three turns.
//!
//! Using it starts a condition on the target, `-start|p1a: Snorlax|move: Taunt`, and
//! fails if it's already there. Effects that keep conditions off, such as Aroma Veil,
//! are asked first (`status_guards.rs`). It lasts 3 turns, counting the one it starts
//! in, or 4 if its target has been on the field since before this turn and has already
//! moved, as Showdown's `onStart` adds one then. It counts down at the end of the turn,
//! in step 15 (`end_of_turn.rs`), and says `-end|p1a: Snorlax|move: Taunt` when it
//! runs out. Baton Pass passes it on, as Showdown's has no `noCopy`.
//!
//! While it's there:
//!
//! - as each turn starts, its holder's status moves are disabled: Showdown's
//!   `onDisableMove`, in the `DisableMove` event (`disable_move.rs`); with nothing left,
//!   its holder Struggles (`moves/struggle.rs`);
//! - a status move chosen before Taunt started is stopped as its holder goes to use it,
//!   `cant|p1a: Snorlax|move: Taunt|Nasty Plot`, taking no PP: Showdown's `onBeforeMove`,
//!   at priority 5 (`move_checks.rs`).
//!
//! Showdown leaves Me First usable, but no Pokémon in Champions learns it.
//!
//! It also holds the state struct [`Taunt`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use ps_data::MoveCategory;
use serde::{Deserialize, Serialize};

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::disable_move::disable_each;
use crate::effects::Hooks;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

fn id() -> MoveId {
    MoveId::new("taunt").expect("Taunt is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        // Showdown's `addVolatile` fails on a Pokémon that has it already.
        if pokemon.hp() == 0 || has(battle, target) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) = battle.volatile_refused(target, "taunt", user, effect())? {
            return Ok(refusal.into());
        }
        let pokemon = battle.state.pokemon(target);
        let turns = if pokemon.active_turns() > 0 && !battle.will_move(target) {
            4
        } else {
            3
        };
        battle.start_volatile(target, Volatile::Taunt(Taunt {}), Some(turns));
        battle.add_start(target, Arg::Effect(effect()));
        Ok(HitOutcome::Did)
    },
};

/// What the condition does at the moments the event runner runs: it disables its
/// holder's status moves as the turn starts, and stops one as its holder goes to use it
/// anyway (`onBeforeMove`, priority 5).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(crate::move_checks::BeforeMove {
        priority: 5,
        run: |battle, _, user, id| Ok(!stops_move(battle, user, id)),
    }),
    disable_move: Some(|battle, _, pokemon, disabled| {
        let battle = &*battle;
        disable_each(battle, pokemon, disabled, |id| blocks(battle, id));
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond disabling and stopping moves: it counts down at the
/// end of the turn, and says so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(15),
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

fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Taunt>()
        .is_some()
}

fn blocks(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()].category == MoveCategory::Status
}

/// Stops a status move as a taunted Pokémon goes to use it, and says so.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !has(battle, user) || !blocks(battle, id) {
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

/// Taunt's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Taunt {}
