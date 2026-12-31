//! Recharging after a move such as Hyper Beam: Showdown's `mustrecharge` condition.
//!
//! A move whose data gives its user `mustrecharge` (`self.volatileStatus`) starts it once
//! it hits, along with its other changes to its user (`side_effects.rs`):
//! `-mustrecharge|p1a: Snorlax`. It lasts two turns, counted down at the end of each
//! (`end_of_turn.rs`).
//!
//! Until it's gone, the Pokémon is locked into recharging (`onLockMove`,
//! `options/lock.rs`). As the next turn starts it's trapped, and its player is told so
//! even if it's the last on its side's field (`options/restrictions.rs`), and its
//! request offers only Recharge, which isn't a move and takes no target (`options.rs`).
//! Choosing its first move, or leaving the choice to Showdown, chooses Recharge
//! (`turn_choice.rs`). Showdown also takes a Recharge named rather than numbered, but
//! gives it a target then, so naming it without one is refused as invalid; the engine's
//! choices are only by number.
//!
//! Recharge goes in the turn's order as a move with priority 0. When its turn comes, the
//! condition stops it before anything else can, at priority 11 in `BeforeMove`:
//! `cant|p1a: Snorlax|recharge`, and the condition ends. Showdown's also ends Truant's
//! condition, which isn't ported.
//!
//! Before that, Showdown aims Recharge: `chooseMove` gives it the place its user's last
//! move was aimed at, but Recharge isn't a real move and has no target type, so
//! `getTarget` finds that place invalid and picks a foe at random (`getRandomTarget`).
//! The pick changes nothing and the harness doesn't name it, so the engine doesn't make
//! it.
//!
//! It also holds the state struct [`MustRecharge`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;

use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::{Arg, LineKind, Locked, Pokemon, PokemonId, StepError};

/// Showdown's id for the condition.
const ID: &str = "mustrecharge";

/// What the condition does beyond stopping its holder's move: it lasts two turns, and
/// ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: it locks its holder
/// into recharging (`onLockMove`, `options/lock.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    lock_move: Some(|_, _| Some(Locked::Recharge)),
    ..Hooks::NONE
};

/// How many turns the condition lasts, counting the one it starts in.
const TURNS: u8 = 2;

/// Whether a Pokémon has to recharge.
fn must(pokemon: &Pokemon) -> bool {
    pokemon.volatiles().get::<MustRecharge>().is_some()
}

/// Starts the condition on a move's user, and says so, unless it's already there.
pub(crate) fn start(battle: &mut Battle<'_>, user: PokemonId) {
    if must(battle.state.pokemon(user)) {
        return;
    }
    let condition = Volatile::MustRecharge(MustRecharge {});
    battle.start_volatile(user, condition, Some(TURNS));
    let args = vec![battle.pokemon_arg(user)];
    battle.add(LineKind::MustRecharge, args);
}

/// Recharges, when the Pokémon's turn to act comes: the condition stops it, and ends.
///
/// # Errors
///
/// If the condition has already gone, which nothing the engine has can do. No Champions
/// battle reaches it: Showdown's `mustrecharge` is taken away only by its own
/// `onBeforeMove`, and by leaving the field, which cancels the action; it lasts two
/// turns, past the action it locks in.
pub(crate) fn run(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    if battle.state.pokemon(user).hp() == 0 || battle.state.position(user).is_none() {
        return Ok(());
    }
    if !must(battle.state.pokemon(user)) {
        return Err(StepError::Unported(Cow::Borrowed(
            "Recharge without having to recharge",
        )));
    }
    battle.remove_condition(At::Volatile(user, ID));
    battle.add_cant(user, Arg::Text("recharge".into()));
    Ok(())
}

/// Having to recharge: it has no state of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MustRecharge {}
