//! Focus Energy: raises its user's critical-hit stage by 2.
//!
//! It starts a condition on its user (`focusenergy`) as Showdown's `addVolatile` does:
//! it fails if the user has it already, and effects that keep conditions off are asked
//! (`status_guards.rs`). Then its state is numbered, and its `onStart` fails if the user
//! has Dragon Cheer's raise (`moves/dragoncheer.rs`), which takes it away again.
//! Otherwise it says `-start|p1a: Kingambit|move: Focus Energy`. The condition adds 2 to
//! its holder's critical-hit stage (`damage/crit.rs`), and lasts while its holder is on
//! the field. Baton Pass passes it on, as Showdown's has no `noCopy`, and Psych Up copies
//! it silently (`moves/psychup.rs`).
//!
//! It also holds the state struct [`FocusEnergy`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use super::MoveHooks;
use super::dragoncheer::DragonCheer;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::status_guards::Refusal;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag, Visibility};

/// Its id, as the move's and the condition's.
pub(crate) const ID: &str = "focusenergy";

/// How much it raises its holder's critical-hit stage.
pub(crate) const STAGES: u8 = 2;

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Focus Energy is a move"))
}

/// What the condition does beyond raising the stage: it lasts while its holder is on the
/// field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 || pokemon.volatiles().get::<FocusEnergy>().is_some() {
            return Ok(false);
        }
        match battle.volatile_refused(target, ID, user, effect())? {
            Some(Refusal::Loud) => return Ok(false),
            Some(Refusal::Quiet) => return Ok(true),
            None => {}
        }
        Ok(start(battle, target, false))
    },
};

/// Starts the condition on a Pokémon that has passed the checks before its state is
/// made, as its `onStart` does: it doesn't start beside Dragon Cheer's raise, though its
/// state is numbered. Its line is `[silent]` if it's copied, as by Psych Up. Says whether
/// it started.
pub(crate) fn start(battle: &mut Battle<'_>, target: PokemonId, copied: bool) -> bool {
    if battle
        .state
        .pokemon(target)
        .volatiles()
        .get::<DragonCheer>()
        .is_some()
    {
        let on_field = battle.state.position(target).is_some();
        battle.take_start_order(on_field);
        return false;
    }
    battle.start_volatile(target, Volatile::FocusEnergy(FocusEnergy {}), None);
    let mut args = vec![battle.pokemon_arg(target), Arg::Effect(effect())];
    if copied {
        args.push(Arg::Tag(Tag::Silent, None));
    }
    battle.add(LineKind::VolatileStart, args);
    true
}

/// Whether a Pokémon has Focus Energy's raise.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<FocusEnergy>()
        .is_some()
}

/// Focus Energy's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FocusEnergy {}
