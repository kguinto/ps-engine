//! Toxic Spikes: sets poison spikes on the foes' side, up to two layers, which poison
//! each Pokémon on the ground that comes onto it, for good.
//!
//! It's a condition on the side. Used again while it's there, it adds a second layer,
//! saying so as it did the first, or fails if there are two already: Showdown's
//! `onSideRestart`. It's aimed at the foes' side (`targets.rs`), so it can't miss, and a
//! substitute doesn't stop it.
//!
//! A Pokémon that comes onto the side and is on the ground (`grounded.rs`) clears the
//! spikes away if it's a Poison type, saying `-sideend` with `[of]` naming it, as
//! Showdown's `onSwitchIn`. That happens with the other effects of Pokémon coming in
//! (`switch_in.rs`), so when two come in together and the faster clears them, they no
//! longer act on the other. A Steel type is left alone. Any other is poisoned, or badly
//! poisoned with two layers, as Showdown's `trySetStatus`, by the foe on the left, even
//! one that has fainted (`set_status.rs`): nothing is said if it can't be, as when it
//! has a status already or Immunity. Showdown keeps Heavy-Duty Boots' holder out of
//! their way too, but Champions has no Heavy-Duty Boots.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, SideCondition, ToxicSpikes};
use crate::grounded::Grounded;
use crate::moves::HitOutcome;
use crate::{
    Arg, Effect, LineKind, MoveId, PokemonId, Position, SideId, Slot, StatusId, StepError, TypeName,
};

/// The most layers there can be.
const MOST: u8 = 2;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| Ok(HitOutcome::from(lay(battle, target.side))),
};

/// Lays a layer of Toxic Spikes on `side`, saying so, or nothing if there are two
/// already: what the move does, and Toxic Debris (`effects/abilities/toxicdebris.rs`).
/// Whether a layer was laid.
pub(crate) fn lay(battle: &mut Battle<'_>, side: SideId) -> bool {
    let layers = battle
        .state
        .side(side)
        .conditions()
        .get::<ToxicSpikes>()
        .map(|spikes| spikes.layers);
    let spikes = SideCondition::ToxicSpikes(ToxicSpikes {
        layers: layers.map_or(1, |layers| layers + 1),
    });
    match layers {
        None => battle.start_side_condition(side, spikes.clone(), None),
        Some(layers) if layers >= MOST => return false,
        Some(_) => battle.change_side_condition(side, spikes.clone()),
    }
    battle.add(
        LineKind::SideStart,
        vec![Arg::Side(side), Arg::Effect(spikes.effect())],
    );
    true
}

/// Whether `side` has as many layers as there can be.
pub(crate) fn full(battle: &Battle<'_>, side: SideId) -> bool {
    battle
        .state
        .side(side)
        .conditions()
        .get::<ToxicSpikes>()
        .is_some_and(|spikes| spikes.layers >= MOST)
}

/// What the condition does beyond acting on Pokémon coming in: nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Acts on a Pokémon coming onto the side.
///
/// # Errors
///
/// If something that would stop the poison is unported, or a roll can't be made.
pub(crate) fn switch_in(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    if battle.grounded(pokemon) != Grounded::Yes {
        return Ok(());
    }
    let side = pokemon.side;
    let spikes = Effect::Move(MoveId::new("toxicspikes").expect("a move"));
    let types = battle.state.pokemon(pokemon).types();
    if types.contains(&TypeName::Poison) {
        let of = battle.pokemon_arg(pokemon);
        let args = vec![Arg::Side(side), Arg::Effect(spikes), Arg::of(of)];
        battle.add(LineKind::SideEnd, args);
        battle.remove_condition(At::Side(side, "toxicspikes"));
        return Ok(());
    }
    if types.contains(&TypeName::Steel) {
        return Ok(());
    }
    let layers = battle
        .state
        .side(side)
        .conditions()
        .get::<ToxicSpikes>()
        .map_or(1, |spikes| spikes.layers);
    let status = if layers >= MOST {
        StatusId::Tox
    } else {
        StatusId::Psn
    };
    // Showdown's `side.foe.active[0]`: whoever is on the left, fainted or not.
    let source = battle
        .state
        .at(Position::new(side.foe(), Slot::A))
        .unwrap_or(pokemon);
    battle.try_set_status(pokemon, status, source, spikes)?;
    Ok(())
}
