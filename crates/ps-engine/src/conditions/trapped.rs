//! Being trapped by a move such as Mean Look (`trapped`), and having trapped someone
//! (`trapper`): two conditions Showdown links, one on each Pokémon.
//!
//! The move starts `trapped` on its target, `-activate|p1a: Snorlax|trapped`, naming its
//! user, and `trapper` on its user if it hasn't one already. It does nothing to a target
//! that's trapped already, nor if either Pokémon has fainted: Showdown's `addVolatile`
//! with a linked condition. No effect in Champions keeps either condition off
//! (`TryAddVolatile`), so none is asked, and no type is immune to it: the moves keep it
//! off a Ghost type themselves, as Mean Look's `onTryImmunity` does. Before 2026.9.9 the
//! type chart makes a Ghost type immune to `trapped` instead, so it isn't started on
//! one, silently, and the moves don't check ([`moves_check_ghosts`]).
//!
//! As each turn starts, `trapped` traps its holder openly, unless it's a Ghost type: its
//! `onTrapPokemon`, in the `TrapPokemon` event (`trap_pokemon.rs`). Neither condition
//! does anything else, and Baton Pass passes neither on (`noCopy`).
//!
//! Both end when either Pokémon leaves the field, by switching or fainting, with no line:
//! Showdown's `clearVolatile` unlinks each condition it takes away
//! (`removeLinkedVolatiles`). The trapper's goes once none of the Pokémon it trapped is
//! left. A Pokémon with no HP keeps its condition, as Showdown's `removeVolatile` does
//! nothing to one, until it faints itself.
//!
//! No Retreat starts `trapped` on its own user with no link (`moves/noretreat.rs`): its
//! state names the Pokémon itself, as Showdown's does, and it lasts until its holder
//! leaves. Jaw Lock links two of each, one pair each way (`moves/jawlock.rs`), so either
//! leaving frees the other.
//!
//! It also holds the state structs [`Trapped`] and [`Trapper`], which the matching
//! variants of [`Volatile`](crate::conditions::Volatile) wrap.

use super::{At, ConditionHooks, Volatile};
use crate::Visibility;
use crate::battle::Battle;
use crate::effects::{Hooks, Trap};
use crate::trap_pokemon::can_be_trapped;
use crate::{Arg, PatchId, PokemonId};
use serde::{Deserialize, Serialize};

const TRAPPED_ID: &str = "trapped";
const TRAPPER_ID: &str = "trapper";

/// The first patch whose Showdown leaves a Ghost type's immunity to `trapped` to the
/// moves that start it (`runTrappingImmunity`), rather than to the type chart.
const MOVES_CHECK_GHOSTS_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Whether the moves that start `trapped` keep it off a Ghost type themselves, as they
/// do from [`MOVES_CHECK_GHOSTS_FROM`]. Before then the type chart does, so `trapped`
/// doesn't start on one ([`start`]).
pub(crate) fn moves_check_ghosts(battle: &Battle<'_>) -> bool {
    battle.state.patch() >= MOVES_CHECK_GHOSTS_FROM
}

/// Whether the type chart keeps `trapped` off a Pokémon: a Ghost type, before
/// [`MOVES_CHECK_GHOSTS_FROM`]. Showdown's `addVolatile` checks it after the rest, saying
/// nothing.
fn immune(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    !moves_check_ghosts(battle) && !can_be_trapped(battle, pokemon)
}

/// What `trapped` does beyond trapping its holder: nothing. It lasts until it's unlinked.
pub(crate) const TRAPPED: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// What `trapped` does at the moments the event runner runs: as each turn starts, it
/// traps its holder openly.
pub(crate) const TRAPPED_EVENTS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: 0,
        run: |battle, _, pokemon, traps| traps.try_trap(battle, pokemon, false),
    }),
    ..Hooks::NONE
};

/// What `trapper` does: nothing. It lasts until it's unlinked.
pub(crate) const TRAPPER: ConditionHooks = ConditionHooks {
    // It has no line of its own.
    visibility: Visibility::Internal,
    ..TRAPPED
};

/// Traps `target`, as `source`'s move asks, and says whether it did: Showdown's
/// `target.addVolatile('trapped', source, move, 'trapper')`. Before 2026.9.9 it does
/// nothing to a Ghost type ([`moves_check_ghosts`]).
pub(crate) fn start(battle: &mut Battle<'_>, target: PokemonId, source: PokemonId) -> bool {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0
        || battle.state.pokemon(source).hp() == 0
        || pokemon.volatiles().contains(TRAPPED_ID)
        || immune(battle, target)
    {
        return false;
    }
    battle.start_volatile(target, Volatile::Trapped(Trapped { source }), None);
    battle.add_activate(target, Arg::Text(TRAPPED_ID.into()));
    if !battle
        .state
        .pokemon(source)
        .volatiles()
        .contains(TRAPPER_ID)
    {
        battle.start_volatile(source, Volatile::Trapper(Trapper {}), None);
    }
    true
}

/// Traps `pokemon` with no link to another Pokémon, and says whether it did: Showdown's
/// `addVolatile('trapped')` from No Retreat, from 2026.9.9. It does nothing to a Pokémon
/// trapped that way already, or that has fainted. From then on the type chart keeps no
/// type off `trapped` ([`moves_check_ghosts`]), so a Ghost type is trapped too.
pub(crate) fn start_unlinked(battle: &mut Battle<'_>, pokemon: PokemonId) -> bool {
    let state = battle.state.pokemon(pokemon);
    if state.hp() == 0 || state.volatiles().contains(TRAPPED_ID) {
        return false;
    }
    let trapped = Volatile::Trapped(Trapped { source: pokemon });
    battle.start_volatile(pokemon, trapped, None);
    battle.add_activate(pokemon, Arg::Text(TRAPPED_ID.into()));
    true
}

// No Retreat's `trapped` and the moves' own Ghost check came in the same Showdown change,
// and the code relies on it: [`start_unlinked`], which No Retreat calls from its patch,
// skips the type chart's immunity, which is right only once the type chart keeps no type
// off `trapped`. Were No Retreat's cut-off earlier, a Ghost type using it in between
// would be trapped where Showdown leaves it free.
const _: () = {
    let ghosts = MOVES_CHECK_GHOSTS_FROM;
    let no_retreat = crate::moves::noretreat::STARTS_TRAPPED_FROM;
    assert!(
        ghosts.year == no_retreat.year
            && ghosts.month == no_retreat.month
            && ghosts.day == no_retreat.day,
        "No Retreat starts `trapped` from the patch moves check Ghost types themselves"
    );
};

/// Whether a Pokémon is trapped by a move such as Mean Look, or by No Retreat.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .contains(TRAPPED_ID)
}

/// Ends the conditions linked to a Pokémon leaving the field, on the Pokémon they link it
/// to, in the order its own started.
pub(crate) fn unlink(battle: &mut Battle<'_>, leaving: PokemonId) {
    let linked: Vec<&'static str> = battle
        .state
        .pokemon(leaving)
        .volatiles()
        .iter()
        .map(|state| super::ConditionKind::id(state.condition()))
        .filter(|id| [TRAPPED_ID, TRAPPER_ID].contains(id))
        .collect();
    for id in linked {
        if id == TRAPPED_ID {
            free_trapper(battle, leaving);
        } else {
            free_trapped(battle, leaving);
        }
    }
}

/// The trapped Pokémon `leaving` is no longer linked to the Pokémon that trapped it,
/// whose `trapper` ends if it trapped no one else.
fn free_trapper(battle: &mut Battle<'_>, leaving: PokemonId) {
    let Some(&Trapped { source }) = battle.state.pokemon(leaving).volatiles().get::<Trapped>()
    else {
        return;
    };
    // No Retreat's names its holder, and isn't linked.
    if source == leaving {
        return;
    }
    let others = trapped_by(battle, source)
        .into_iter()
        .any(|other| other != leaving);
    if !others && battle.state.pokemon(source).hp() > 0 {
        battle.remove_condition(At::Volatile(source, TRAPPER_ID));
    }
}

/// The Pokémon that `leaving` trapped go free, in the order they were trapped.
fn free_trapped(battle: &mut Battle<'_>, leaving: PokemonId) {
    for trapped in trapped_by(battle, leaving) {
        if battle.state.pokemon(trapped).hp() > 0 {
            battle.remove_condition(At::Volatile(trapped, TRAPPED_ID));
        }
    }
}

/// The Pokémon on the field that `source` trapped, in the order they were trapped.
fn trapped_by(battle: &Battle<'_>, source: PokemonId) -> Vec<PokemonId> {
    let mut found: Vec<_> = battle
        .state
        .active()
        .into_iter()
        .filter_map(|(_, id)| {
            let state = battle.state.pokemon(id).volatiles().entry::<Trapped>()?;
            match state.condition() {
                Volatile::Trapped(trapped) if trapped.source == source && id != source => {
                    Some((state.order(), id))
                }
                _ => None,
            }
        })
        .collect();
    found.sort_by_key(|&(order, _)| order);
    found.into_iter().map(|(_, id)| id).collect()
}

/// The state of being trapped by a move such as Mean Look: the Pokémon that trapped it,
/// which Showdown links it to (`linkedPokemon`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Trapped {
    /// The move's user, or for No Retreat's, its holder.
    pub source: PokemonId,
}

/// The state of having trapped a Pokémon with a move such as Mean Look: none of its own.
/// The Pokémon it trapped each name it in theirs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Trapper {}
