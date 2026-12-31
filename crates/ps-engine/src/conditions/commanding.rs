//! Being inside a partner's mouth through Commander (`commanding`, on Tatsugiri), and
//! having a Tatsugiri inside one's mouth (`commanded`, on Dondozo): the two conditions
//! Commander starts together (`effects/abilities/commander.rs`).
//!
//! `commanded` names the Tatsugiri inside, as Showdown's `source` does, for Order Up
//! (`moves/orderup.rs`). As it starts, it raises its holder's Attack, Special Attack,
//! Speed, Defense and Special Defense by 2 each, in that order, as the condition's own
//! change, caused by the Tatsugiri: `-boost|p1a: Dondozo|atk|2` and so on.
//!
//! Both keep their holder on the field. A move can't force it out, and stops at the
//! condition without saying so (Showdown's `onDragOut`, priority 2, gives `false`), so a
//! status move such as Roar fails, `-fail` (`drag.rs`). As each turn starts, it's
//! trapped openly, after everything else in `TrapPokemon` (priority -11), so a Shed Shell
//! or Run Away can't free it, and a Ghost type stays trapped too: Showdown sets
//! `trapped` straight, not through `tryTrap`.
//!
//! A Pokémon with `commanding` is out of reach. Moves aren't aimed at it, nor do spread
//! moves hit it (`targets.rs`, `spread_target.rs`, `smart_target.rs`), it dodges any
//! move that still reaches the steps of a hit, as Future Sight's (`hit_steps.rs`), and
//! its `onInvulnerability` makes it dodge a move that asks that event of its own, as
//! Perish Song does. It makes no choice while it's inside (`turn_choice.rs`), its
//! request says `commanding` (`ask.rs`), and any move it chose this turn is canceled
//! (`turn.rs`).
//!
//! Neither has a line of its own, and Baton Pass passes neither on (`noCopy`). They last
//! until their holders leave the field; `commanding` also ends, with no line, once its
//! holder has no partner Dondozo, as when Dondozo faints (`effects/abilities/commander.rs`).
//!
//! It also holds the state structs [`Commanding`] and [`Commanded`], which the matching
//! variants of [`Volatile`](crate::conditions::Volatile) wrap.

use super::{ConditionHooks, Volatile};
use crate::battle::Battle;
use crate::drag::DragOut;
use crate::effects::{Hooks, Trap};
use crate::invulnerability::{Invulnerability, Reach};
use crate::pokemon::Trapping;
use crate::{BoostStat, ConditionId, Effect, PokemonId, StepError, Visibility};
use serde::{Deserialize, Serialize};

/// Showdown's id for Tatsugiri's condition.
pub(crate) const COMMANDING_ID: &str = "commanding";
/// Showdown's id for Dondozo's condition.
pub(crate) const COMMANDED_ID: &str = "commanded";

/// What `commanding` does beyond its hooks: nothing. It has no line of its own.
pub(crate) const COMMANDING: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Internal,
};

/// What `commanded` does beyond its hooks: nothing more once it has started, but its
/// start raises its holder's stats, which writes lines.
pub(crate) const COMMANDED: ConditionHooks = ConditionHooks {
    visibility: Visibility::Log,
    ..COMMANDING
};

/// What either does at the moments the event runner runs: it stops a move forcing its
/// holder out, and traps it as each turn starts.
const KEPT_ON_FIELD: Hooks = Hooks {
    drag_out: Some(DragOut {
        priority: 2,
        refuses: true,
        run: |_, _| false,
    }),
    trap_pokemon: Some(Trap {
        priority: -11,
        run: |_, _, _, traps| traps.trapped = Trapping::Openly,
    }),
    ..Hooks::NONE
};

/// What `commanded` does at the moments the event runner runs.
pub(crate) const COMMANDED_EVENTS: Hooks = KEPT_ON_FIELD;

/// What `commanding` does at the moments the event runner runs: as `commanded`, and its
/// holder dodges a move that asks whether it's out of reach.
pub(crate) const COMMANDING_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, _| Ok(Some(Reach::Dodged)),
    }),
    ..KEPT_ON_FIELD
};

/// Whether a Pokémon is inside its partner's mouth: Showdown's
/// `volatiles['commanding']`.
pub(crate) fn is_commanding(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .contains(COMMANDING_ID)
}

/// Whether a move can't be aimed at a Pokémon: it has fainted, or it's inside its
/// partner's mouth. Champions' `getTarget`, `getRandomTarget` and `getMoveTargets` check
/// the two together.
pub(crate) fn out_of_reach(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle.fainted(pokemon) || is_commanding(battle, pokemon)
}

/// Whether a Pokémon has either condition, which Eject Button checks.
pub(crate) fn kept_on_field(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    let volatiles = battle.state.pokemon(pokemon).volatiles();
    volatiles.contains(COMMANDING_ID) || volatiles.contains(COMMANDED_ID)
}

/// The Tatsugiri inside a Pokémon's mouth, if it has one: `commanded`'s `source`.
pub(crate) fn commander_of(battle: &Battle<'_>, pokemon: PokemonId) -> Option<PokemonId> {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Commanded>()
        .map(|state| state.source)
}

/// The species data of a Pokémon's base forme, as Showdown's `pokemon.baseSpecies`, whose
/// base species Commander checks and whose form Order Up reads.
pub(crate) fn base_forme(battle: &Battle<'_>, pokemon: PokemonId) -> &'static ps_data::Species {
    let id = battle.state.pokemon(pokemon).base_species();
    battle.patch.pokedex[id.data_id()]
}

/// The base species of a Pokémon's base forme, as Showdown's
/// `pokemon.baseSpecies.baseSpecies`.
pub(crate) fn base_species_name(battle: &Battle<'_>, pokemon: PokemonId) -> &'static str {
    let species = base_forme(battle, pokemon);
    species.base_species.as_deref().unwrap_or(&species.name)
}

/// Puts `tatsugiri` inside `dondozo`'s mouth: `commanding` on the one, then `commanded`
/// on the other, whose start raises its stats.
///
/// # Errors
///
/// If raising the stats needs something that isn't ported.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    tatsugiri: PokemonId,
    dondozo: PokemonId,
) -> Result<(), StepError> {
    battle.start_volatile(tatsugiri, Volatile::Commanding(Commanding {}), None);
    let state = Commanded { source: tatsugiri };
    battle.start_volatile(dondozo, Volatile::Commanded(state), None);
    let raises = [
        (BoostStat::Atk, 2),
        (BoostStat::Spa, 2),
        (BoostStat::Spe, 2),
        (BoostStat::Def, 2),
        (BoostStat::Spd, 2),
    ];
    let commanded = Effect::Condition(ConditionId::new(COMMANDED_ID).expect("a condition"));
    battle.boost(dondozo, &raises, Some(tatsugiri), commanded, false)?;
    Ok(())
}

/// `commanding`'s state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Commanding {}

/// `commanded`'s state, which Showdown keeps on its `effectState`: the Tatsugiri inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Commanded {
    /// The Tatsugiri inside its holder's mouth.
    pub source: PokemonId,
}
