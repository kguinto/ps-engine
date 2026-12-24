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
//! longer act on the other. A Steel type is left alone. Any other would be poisoned, or
//! badly poisoned with two layers, by the foe on the left, which isn't supported yet.
//! Showdown keeps Heavy-Duty Boots' holder out of their way too, but Champions has no
//! Heavy-Duty Boots.

use std::borrow::Cow;

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, SideCondition, ToxicSpikes};
use crate::grounded::Grounded;
use crate::{Arg, Effect, LineKind, PokemonId, StepError, Tag, TypeName};

/// The most layers there can be.
const MOST: u8 = 2;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let side = target.side;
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
            Some(layers) if layers >= MOST => return Ok(false),
            Some(_) => battle.change_side_condition(side, spikes.clone()),
        }
        battle.add(
            LineKind::SideStart,
            vec![Arg::Side(side), Arg::Effect(spikes.effect())],
        );
        Ok(true)
    },
};

/// What the condition does beyond acting on Pokémon coming in: nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    drag_out: None,
};

/// Acts on a Pokémon coming onto the side.
///
/// # Errors
///
/// If it would poison the Pokémon, which isn't supported yet.
pub(crate) fn switch_in(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    if battle.grounded(pokemon) != Grounded::Yes {
        return Ok(());
    }
    let types = battle.state.pokemon(pokemon).types();
    if types.contains(&TypeName::Poison) {
        let side = pokemon.side;
        let spikes = Effect::Move(crate::MoveId::new("toxicspikes").expect("a move"));
        let of = Arg::Pokemon(battle.pokemon_ref(pokemon));
        let args = vec![
            Arg::Side(side),
            Arg::Effect(spikes),
            Arg::Tag(Tag::Of, Some(Box::new(of))),
        ];
        battle.add(LineKind::SideEnd, args);
        battle.remove_condition(At::Side(side, "toxicspikes"));
        return Ok(());
    }
    if types.contains(&TypeName::Steel) {
        return Ok(());
    }
    Err(StepError::Unported(Cow::Borrowed(
        "move: Toxic Spikes poisoning a Pokémon coming in",
    )))
}
