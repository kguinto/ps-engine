//! The `Immunity` event: whether an effect makes a Pokémon immune to a status or to a
//! weather's harm, the part of Showdown's `runStatusImmunity` after the types' own
//! immunity.
//!
//! Showdown asks it as a status is about to start (`setStatus`, `set_status.rs`), with
//! the status, plain poison for toxic, and as a sandstorm is about to hurt a Pokémon
//! (`spreadDamage`, `conditions/weather.rs`), with the weather, and as Effect Spore is
//! about to act on an attacker (`effects/abilities/effectspore.rs`), with powder, which
//! Overcoat makes its holder immune to. It asks it too as infatuation is about to start
//! (`moves/attract.rs`), with `attract`, which Oblivious makes its holder immune to; it
//! asks it of no other condition, as no other effect in Champions makes anyone immune to
//! one. The types' immunity,
//! which Showdown checks first, stays with each caller (`type_chart.rs`), and only if
//! the Pokémon's types don't make it immune is the event asked. Its handlers
//! (Showdown's `onImmunity`) come from the Pokémon's own effects, its side's conditions
//! and the field's, each from its hook table ([`Hooks::immunity`]), as a sandstorm can't
//! hurt a Pokémon with Sand Veil and the sun keeps a Pokémon from being frozen. The
//! first that makes it immune ends the event, as Showdown's handler does by returning
//! `false`. Showdown says nothing here unless the caller asks, and no caller the engine
//! has does.
//!
//! No ported handlers can tie: a Pokémon has one ability, it is in the middle of Dig or
//! Dive but never both (`semi_invulnerable.rs`), and its ability, that condition and the
//! field's weather have different sub-orders. So the event has no roll name
//! ([`Battle::run_untied_event`]). In Showdown Magnet Rise's condition answers too, for
//! Ground, and ties with Dig's or Dive's, but their order can't matter, as each answers
//! for something different and neither says anything; the engine works Magnet Rise's out
//! where it checks who is grounded (`grounded.rs`). Showdown also asks allies', foes' and
//! everyone's handlers (`onAllyImmunity` and the like), which no effect in Champions has.

use std::ops::ControlFlow;

use ps_data::StatusId;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner::{self, Found};
use crate::trace::Bearer;
use crate::{Handler, PokemonId, StepError};

/// What a Pokémon may be immune to: Showdown's `type` argument to `runStatusImmunity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImmunityTo {
    /// A status about to start; toxic is asked as plain poison.
    Status(StatusId),
    /// A sandstorm's harm at the end of the turn.
    Sandstorm,
    /// Powder, as Effect Spore asks of the Pokémon that touched its holder.
    Powder,
    /// Infatuation about to start (`moves/attract.rs`), which Oblivious makes its holder
    /// immune to.
    Attract,
}

/// Whether an effect makes its holder immune, and its priority: higher goes first.
/// Showdown gives no `onImmunity` a priority, so every one is 0.
#[derive(Clone, Copy)]
pub(crate) struct Immunity {
    /// Showdown's `onImmunityPriority`.
    pub priority: i8,
    /// Called with the effect's holder, the Pokémon asked about and what it may be
    /// immune to. It says whether the effect makes the Pokémon immune. It can't change
    /// anything or fail, as no `onImmunity` in Showdown does either, so the sandstorm can
    /// ask ahead who it will hurt ([`immune_ahead`]).
    pub run: fn(&Battle<'_>, Bearer, PokemonId, ImmunityTo) -> bool,
}

/// Whether an effect makes a Pokémon immune: runs the `Immunity` event.
///
/// # Errors
///
/// If two handlers tie, which none ported can ([`Battle::run_untied_event`]).
pub(crate) fn made_immune(
    battle: &mut Battle<'_>,
    pokemon: PokemonId,
    to: ImmunityTo,
) -> Result<bool, StepError> {
    let found = handlers(battle, pokemon);
    let mut immune = false;
    battle.run_untied_event(found, |battle, handler| {
        immune = (handler.hook)(battle, handler.holder, pokemon, to);
        Ok(if immune {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    })?;
    Ok(immune)
}

/// Whether an effect would make a Pokémon immune, asked ahead without running the event:
/// for working out who a sandstorm will hurt before it hurts anyone, in the order it
/// will (`conditions/weather.rs`). It leaves nothing in the trace.
pub(crate) fn immune_ahead(battle: &Battle<'_>, pokemon: PokemonId, to: ImmunityTo) -> bool {
    handlers(battle, pokemon)
        .iter()
        .any(|handler| (handler.hook)(battle, handler.holder, pokemon, to))
}

type Run = fn(&Battle<'_>, Bearer, PokemonId, ImmunityTo) -> bool;

/// The event's handlers: the Pokémon's own effects', its side's conditions' and the
/// field's.
fn handlers(battle: &Battle<'_>, pokemon: PokemonId) -> Vec<Found<Run>> {
    let hook = |hooks: &Hooks| hooks.immunity.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, pokemon, Handler::Immunity, hook);
    found.extend(event_runner::on_side(
        &battle.state,
        pokemon.side,
        Handler::Immunity,
        hook,
    ));
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::Immunity,
        hook,
    ));
    found
}
