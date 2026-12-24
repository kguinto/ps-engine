//! Gravity: for 5 turns, this one included, everyone is on the ground, moves are more
//! accurate, and moves that need to be in the air can't be used.
//!
//! It's a condition on the whole field, which fails if it's there already, and says so
//! as it starts (`-fieldstart|move: Gravity`). While it's there:
//!
//! - every Pokémon is on the ground (`grounded.rs`), so Ground moves hit Flying types;
//! - a move's accuracy is multiplied by 6840/4096 (`hit_steps.rs`). Its
//!   `onModifyAccuracy` has priority 0, and a field condition sorts with a Speed of 0,
//!   so it comes after the Pokémon's effects at priority 0 or above and before those
//!   below, such as Compound Eyes, Hustle, Bright Powder and Wide Lens; the order
//!   matters, as each change is rounded;
//! - moves with the `gravity` flag, such as High Jump Kick, are disabled as each turn
//!   starts (`next_turn.rs`), and one chosen before it started can't be used:
//!   `cant|p1a: Snorlax|move: Gravity|High Jump Kick`, at priority 6 in `BeforeMove`,
//!   after flinching and before Imprison (`use_move.rs`).
//!
//! It counts down in step 27 of the end of the turn, with its sub-order 2, and says so
//! when it ends. As it starts it brings down every Pokémon held up by Magnet Rise or in
//! the air from Bounce, in the order of the field: the conditions go without an `-end`,
//! and `-activate|p2b: Metagross|move: Gravity` says so, once for each Pokémon. One
//! brought down from Bounce that hasn't moved yet this turn doesn't strike
//! (`two_turn.rs`). It also ends Telekinesis and Pokémon being in the air from Fly or
//! Sky Drop; none of those is ported.

use ps_data::MoveFlag;

use super::MoveHooks;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, PseudoWeather};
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
            return Ok(false);
        }
        battle.start_pseudo_weather(condition, Some(TURNS));
        battle.add(LineKind::FieldStart, vec![Arg::Effect(condition.effect())]);
        // It brings down everyone in the air from Bounce or held up by Magnet Rise, in the
        // order of the field, saying so once for each, with no `-end` for the conditions.
        for (_, pokemon) in battle.state.active() {
            let mut brought_down = two_turn::bring_down(battle, pokemon);
            if super::magnetrise::has(battle, pokemon) {
                battle.remove_condition(At::Volatile(pokemon, "magnetrise"));
                brought_down = true;
            }
            if brought_down {
                let args = vec![
                    Arg::Pokemon(battle.pokemon_ref(pokemon)),
                    Arg::Effect(condition.effect()),
                ];
                battle.add(LineKind::Activate, args);
            }
        }
        Ok(true)
    },
};

/// What the condition does beyond what other code checks for.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(crate::conditions::counts_down(27, 2)),
    end: Some(end),
    no_copy: false,
    drag_out: None,
};

fn end(battle: &mut Battle<'_>, _: Bearer, effect: Effect) {
    battle.add(LineKind::FieldEnd, vec![Arg::Effect(effect)]);
}

/// Whether Gravity is there.
pub(crate) fn on(battle: &Battle<'_>) -> bool {
    battle.state.field().has(PseudoWeather::Gravity)
}

/// What Gravity does to a move's accuracy, if it's there.
pub(crate) fn accuracy(battle: &Battle<'_>) -> Option<Modifier> {
    on(battle).then(|| Modifier::of(6840))
}

/// Whether Gravity keeps a move from being used.
pub(crate) fn grounds(battle: &Battle<'_>, id: MoveId) -> bool {
    on(battle)
        && battle.patch.moves[id.as_str()]
            .flags
            .contains(&MoveFlag::Gravity)
}

/// Stops a move that Gravity keeps from being used, saying so, as its `onBeforeMove`.
/// Says whether it did.
pub(crate) fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !grounds(battle, id) {
        return false;
    }
    let gravity = Effect::Move(MoveId::new("gravity").expect("Gravity is a move"));
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(gravity),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    true
}
