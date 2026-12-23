//! Recharging after a move such as Hyper Beam: Showdown's `mustrecharge` condition.
//!
//! A move whose data gives its user `mustrecharge` (`self.volatileStatus`) starts it once
//! it hits, along with its other changes to its user (`side_effects.rs`):
//! `-mustrecharge|p1a: Snorlax`. It lasts two turns, counted down at the end of each
//! (`end_of_turn.rs`).
//!
//! Until it's gone, the Pokémon is locked into recharging. As the next turn starts it's
//! trapped, and its player is told so even if it's the last on its side's field
//! (`trapping.rs`), and its request offers only Recharge, which isn't a move and takes no
//! target (`ask.rs`). Choosing its first move, or leaving the choice to Showdown, chooses
//! Recharge (`turn_choice.rs`). Showdown also takes a Recharge named rather than
//! numbered, but gives it a target then, so naming it without one is refused as invalid;
//! the engine's choices are only by number.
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

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, MustRecharge, Volatile};
use crate::{Arg, LineKind, Pokemon, PokemonId, StepError};

/// Showdown's id for the condition.
const ID: &str = "mustrecharge";

/// What the condition does beyond stopping its holder's move: it lasts two turns, and
/// ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    drag_out: None,
};

/// How many turns the condition lasts, counting the one it starts in.
const TURNS: u8 = 2;

/// Whether a Pokémon has to recharge.
pub(crate) fn must(pokemon: &Pokemon) -> bool {
    pokemon.volatiles().get::<MustRecharge>().is_some()
}

/// Starts the condition on a move's user, and says so, unless it's already there.
pub(crate) fn start(battle: &mut Battle<'_>, user: PokemonId) {
    if must(battle.state.pokemon(user)) {
        return;
    }
    let condition = Volatile::MustRecharge(MustRecharge {});
    battle.start_volatile(user, condition, Some(TURNS));
    let args = vec![Arg::Pokemon(battle.pokemon_ref(user))];
    battle.add(LineKind::MustRecharge, args);
}

/// Recharges, when the Pokémon's turn to act comes: the condition stops it, and ends.
///
/// # Errors
///
/// If the condition has already gone, which nothing the engine has can do.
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
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Text("recharge".into()),
    ];
    battle.add(LineKind::Cant, args);
    Ok(())
}
