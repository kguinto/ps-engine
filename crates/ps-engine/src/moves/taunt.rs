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
//! - as each turn starts, its holder's status moves are disabled (`next_turn.rs`), as
//!   Showdown's `onDisableMove`; with nothing left, its holder Struggles
//!   (`moves/struggle.rs`);
//! - a status move chosen before Taunt started is stopped as its holder goes to use it,
//!   `cant|p1a: Snorlax|move: Taunt|Nasty Plot`, taking no PP: Showdown's `onBeforeMove`,
//!   at priority 5 (`move_checks.rs`).
//!
//! Showdown leaves Me First usable, but no Pokémon in Champions learns it.

use ps_data::MoveCategory;

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Taunt, Volatile};
use crate::trace::Holding;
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
            return Ok(false);
        }
        if battle
            .volatile_refused(target, "taunt", user, effect())?
            .is_some()
        {
            return Ok(true);
        }
        let pokemon = battle.state.pokemon(target);
        let turns = if pokemon.active_turns() > 0 && !battle.will_move(target) {
            4
        } else {
            3
        };
        battle.start_volatile(target, Volatile::Taunt(Taunt {}), Some(turns));
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Effect(effect()),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(true)
    },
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
    drag_out: None,
};

fn end(battle: &mut Battle<'_>, holding: Holding, effect: Effect) {
    if let Holding::Pokemon(holder) = holding {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(effect),
        ];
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

/// Whether a Pokémon's Taunt disables one of its moves as the turn starts.
pub(crate) fn disables(battle: &Battle<'_>, pokemon: PokemonId, id: MoveId) -> bool {
    has(battle, pokemon) && blocks(battle, id)
}

/// Stops a status move as a taunted Pokémon goes to use it, and says so.
pub(crate) fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !has(battle, user) || !blocks(battle, id) {
        return false;
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(effect()),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    true
}
