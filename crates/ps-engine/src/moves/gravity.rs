//! Gravity: for 5 turns, this one included, everyone is on the ground, moves are more
//! accurate, and moves that need to be in the air can't be used.
//!
//! It's a condition on the whole field, which fails if it's there already, and says so
//! as it starts (`-fieldstart|move: Gravity`). While it's there:
//!
//! - every Pokémon is on the ground (`grounded.rs`), so Ground moves hit Flying types;
//! - a move's accuracy is multiplied by 6840/4096, in the `ModifyAccuracy` event
//!   (`accuracy.rs`). Its `onModifyAccuracy` has priority 0, and a field condition
//!   sorts with a Speed of 0, so it comes after the Pokémon's effects at priority 0 or
//!   above and before those below, such as Compound Eyes's at -1 and Wide Lens's at -2;
//!   the order matters, as each change is rounded;
//! - moves with the `gravity` flag, such as High Jump Kick, are disabled as each turn
//!   starts, in the `DisableMove` event (`disable_move.rs`), and one chosen before it
//!   started can't be used: `cant|p1a: Snorlax|move: Gravity|High Jump Kick`, at
//!   priority 6 in `BeforeMove`, after flinching and before Imprison (`use_move.rs`).
//!   Nor can one another move calls, such as Sleep Talk: its `onModifyMove` stops it
//!   the same way, with no `move` line (`modify_move.rs`).
//!
//! It counts down in step 27 of the end of the turn, with its sub-order 2, and says so
//! when it ends. As it starts it brings down every Pokémon held up by Magnet Rise or in
//! the air from Fly or Bounce, in the order of the field: the conditions go without an
//! `-end`, and `-activate|p2b: Metagross|move: Gravity` says so, once for each Pokémon.
//! One brought down from Fly or Bounce that hasn't moved yet this turn doesn't strike
//! (`two_turn.rs`). It also ends Telekinesis and Pokémon being in the air from Sky Drop;
//! neither is ported.

use crate::moves::HitOutcome;
use ps_data::MoveFlag;

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, PseudoWeather};
use crate::disable_move::disable_each;
use crate::effects::{Hooks, ModifyAccuracy};
use crate::modify_move::ModifyMove;
use crate::trace::Bearer;
use crate::two_turn;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, _| {
        let condition = PseudoWeather::Gravity;
        if battle.state.field().has(condition) {
            return Ok(HitOutcome::Failed);
        }
        battle.start_pseudo_weather(condition, Some(TURNS));
        battle.add(LineKind::FieldStart, vec![Arg::Effect(condition.effect())]);
        // It brings down everyone in the air from Fly or Bounce or held up by Magnet Rise, in
        // the order of the field, saying so once for each, with no `-end` for the conditions.
        for (_, pokemon) in battle.state.active() {
            let mut brought_down = two_turn::bring_down(battle, pokemon);
            if super::magnetrise::has(battle, pokemon) {
                battle.remove_condition(At::Volatile(pokemon, "magnetrise"));
                brought_down = true;
            }
            if brought_down {
                battle.add_activate(pokemon, Arg::Effect(condition.effect()));
            }
        }
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond what other code checks for.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(crate::conditions::counts_down(27, 2)),
    end: Some(end),
    no_copy: false,
    visibility: Visibility::Log,
};

fn end(battle: &mut Battle<'_>, _: Bearer, effect: Effect) {
    battle.add(LineKind::FieldEnd, vec![Arg::Effect(effect)]);
}

/// Whether Gravity is there.
pub(crate) fn on(battle: &Battle<'_>) -> bool {
    battle.state.field().has(PseudoWeather::Gravity)
}

/// What Gravity does at the moments the event runner runs: as each turn starts, it
/// disables the moves that need to be in the air, and it makes moves more accurate. As
/// a field condition it has a Speed of 0, and comes after every Pokémon's handler at
/// the same priority. Before a move, it stops one that needs to be in the air
/// (`onBeforeMove`, priority 6), after Throat Chop's at the same priority, and it stops
/// one another move calls the same way as it's used (`onModifyMove`).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(crate::move_checks::BeforeMove {
        priority: 6,
        run: |battle, _, user, id| Ok(!stops_move(battle, user, id)),
    }),
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, user, _, usable| Ok(!stops_move(battle, user, usable.id)),
    }),
    modify_accuracy: Some(ModifyAccuracy {
        priority: 0,
        run: |_, _, _, _| Ok(Some(Modifier::of(6840))),
    }),
    disable_move: Some(|battle, _, pokemon, disabled| {
        let battle = &*battle;
        disable_each(battle, pokemon, disabled, |id| airborne(battle, id));
        Ok(())
    }),
    ..Hooks::NONE
};

fn airborne(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Gravity)
}

/// Whether Gravity keeps a move from being used.
pub(crate) fn grounds(battle: &Battle<'_>, id: MoveId) -> bool {
    on(battle) && airborne(battle, id)
}

/// Stops a move that Gravity keeps from being used, saying so, as its `onBeforeMove`.
/// Says whether it did.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !grounds(battle, id) {
        return false;
    }
    let gravity = Effect::Move(MoveId::new("gravity").expect("Gravity is a move"));
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(gravity),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    true
}
