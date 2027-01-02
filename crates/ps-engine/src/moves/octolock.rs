//! Octolock: its target can't switch out while its user is on the field, and its Defense
//! and Special Defense fall at the end of each turn.
//!
//! A Ghost-type target is immune, `-immune|p2a: Gengar`, as its `onTryImmunity` asks
//! (`hit_immunity.rs`). Otherwise it starts a condition on the target,
//! `-start|p2a: Snorlax|move: Octolock|[of] p1a: Grapploct`, naming its user, and fails
//! if the target has it already. The condition:
//!
//! - traps its holder openly as each turn starts while the move's user is on the field,
//!   unless its holder is a Ghost type: Showdown's `onTrapPokemon`, in the `TrapPokemon`
//!   event (`trap_pokemon.rs`);
//! - at the end of each turn, in step 14, lowers its holder's Defense and Special Defense
//!   by 1 each, caused by the move's user through Octolock, so Clear Body stops it and
//!   Defiant answers it (`stat_changes.rs`). If the move's user has left the field,
//!   fainted, or only came in this turn, it ends instead, deleted without a handler:
//!   `-end|p2a: Snorlax|Octolock|[partiallytrapped]|[silent]`. So it outlasts its user's
//!   leaving until the end of the turn, though it stops trapping at once.
//!
//! It goes when its holder leaves the field, and Baton Pass passes it on, as Showdown's
//! has no `noCopy`, still naming the move's user.
//!
//! It also holds the state struct [`Octolock`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::effects::{Hooks, Trap};
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::trap_pokemon::can_be_trapped;
use crate::{Arg, BoostStat, Effect, LineKind, MoveId, PokemonId, StepError, Tag, Visibility};
use serde::{Deserialize, Serialize};

/// Its id, the move's and the condition's.
const ID: &str = "octolock";

fn id() -> MoveId {
    MoveId::new(ID).expect("Octolock is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        if battle.state.pokemon(target).volatiles().contains(ID) {
            return Ok(HitOutcome::Failed);
        }
        battle.start_volatile(target, Volatile::Octolock(Octolock { source: user }), None);
        let of = battle.pokemon_arg(user);
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(Effect::Move(id())),
            Arg::of(of),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(HitOutcome::Did)
    },
};

/// What the move does at the moments the event runner runs: its `onTryImmunity`, as a
/// Ghost type can't be trapped.
pub(super) const EVENTS: Hooks = Hooks {
    try_immunity: Some(|battle, target, _| Ok(can_be_trapped(battle, target))),
    ..Hooks::NONE
};

/// What the condition does at the end of the turn: it lasts while its holder is on the
/// field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(14),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                residual(battle, holder)?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: as each turn starts,
/// it traps its holder openly while the move's user is on the field.
pub(crate) const CONDITION_EVENTS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: 0,
        run: |battle, _, pokemon, traps| {
            let user_on_field = source(battle, pokemon).is_some_and(|user| on_field(battle, user));
            if user_on_field {
                traps.try_trap(battle, pokemon, false);
            }
        },
    }),
    ..Hooks::NONE
};

/// Showdown's `onResidual`.
fn residual(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(user) = source(battle, holder) else {
        return Ok(());
    };
    if !on_field(battle, user) || battle.state.pokemon(user).active_turns() == 0 {
        battle.remove_condition(At::Volatile(holder, ID));
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::MoveCondition(id()),
            Arg::Tag(Tag::PartiallyTrapped, None),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileEnd, args);
        return Ok(());
    }
    let drops = [(BoostStat::Def, -1), (BoostStat::Spd, -1)];
    battle.boost(holder, &drops, Some(user), Effect::Move(id()), false)?;
    Ok(())
}

/// The move's user, if the Pokémon has the condition.
fn source(battle: &Battle<'_>, pokemon: PokemonId) -> Option<PokemonId> {
    let state = battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Octolock>()?;
    Some(state.source)
}

/// Whether the move's user is on the field and hasn't fainted: Showdown's `isActive`.
fn on_field(battle: &Battle<'_>, user: PokemonId) -> bool {
    battle.state.position(user).is_some() && battle.state.pokemon(user).hp() > 0
}

/// Octolock's state, which Showdown keeps on its `effectState`: who used the move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Octolock {
    /// The Pokémon that used the move.
    pub source: PokemonId,
}
