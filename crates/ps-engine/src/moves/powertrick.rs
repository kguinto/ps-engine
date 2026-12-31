//! Power Trick: its user swaps its Attack and Defense stats, and swaps them back when
//! it uses the move again.
//!
//! It starts a condition on its user (`powertrick`), saying
//! `-start|p1a: Shuckle|Power Trick`, and swaps the stats the user has in battle
//! (Showdown's `storedStats`, `pokemon/forme.rs`), not its stat stages. Used while the
//! condition is there, its `onRestart` ends it, saying `-end|p1a: Shuckle|Power Trick`
//! and swapping the stats again; the move still counts as having worked. Whatever
//! changed the stats in between, as Power Split or Guard Split (`moves/statsplit.rs`),
//! is swapped with them, since Showdown swaps whatever is stored.
//!
//! The condition lasts while its holder is on the field, and its stats are worked out
//! afresh when it leaves. Baton Pass passes it on, as Showdown has no `noCopy` for it,
//! and its `onCopy` swaps the Attack and Defense of the Pokémon that comes in
//! (`conditions/copy_volatiles.rs`).
//!
//! It also holds the state struct [`PowerTrick`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StatsTable, Visibility};

/// Its id, as the move's and the condition's.
pub(crate) const ID: &str = "powertrick";

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Power Trick is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 {
            return Ok(false);
        }
        if pokemon.volatiles().get::<PowerTrick>().is_some() {
            battle.end_condition(At::Volatile(target, ID));
            return Ok(true);
        }
        match battle.volatile_refused(target, ID, user, effect())? {
            Some(Refusal::Loud) => return Ok(false),
            Some(Refusal::Quiet) => return Ok(true),
            None => {}
        }
        battle.start_volatile(target, Volatile::PowerTrick(PowerTrick {}), None);
        battle.add_start(target, Arg::BareEffect(effect()));
        swap(battle, target);
        Ok(true)
    },
};

/// What the condition does when it ends: it says so, and swaps the stats back.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: Some(|battle, bearer, effect| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::BareEffect(effect)];
            battle.add(LineKind::VolatileEnd, args);
            swap(battle, holder);
        }
    }),
    no_copy: false,
    visibility: Visibility::Log,
};

/// Swaps a Pokémon's Attack and Defense stats: what the condition does as it starts,
/// ends and is passed on.
pub(crate) fn swap(battle: &mut Battle<'_>, pokemon: PokemonId) {
    let stats = *battle.state.pokemon(pokemon).stats();
    let swapped = StatsTable {
        atk: stats.def,
        def: stats.atk,
        ..stats
    };
    battle.write_stored_stats(pokemon, swapped);
}

/// Power Trick's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PowerTrick {}
