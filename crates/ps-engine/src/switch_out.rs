//! The `SwitchOut` event: what acts as a Pokémon with HP left is about to leave the
//! field, as Showdown's `switchIn` asks before the leaving Pokémon's ability and item
//! end (`send_out.rs`). It runs for a switch its player chose, for one partway through
//! the turn, as after U-turn or an Eject Button, and for one dragged out, as by Roar or
//! a Red Card, but not for a Pokémon that fainted. Natural Cure cures its holder's
//! status then, and Regenerator heals it (`effects/abilities/`).
//!
//! It runs through the event runner (`event_runner.rs`), as Showdown's `runEvent`: each
//! of the Pokémon's own effects answers [`Hooks::switch_out`] from its own file. Only
//! abilities answer it in Champions, and a Pokémon has one, so nothing can tie and the
//! event has no roll name ([`Battle::run_untied_event`]). No effect in Champions has an
//! `onAllySwitchOut`, `onFoeSwitchOut` or `onAnySwitchOut`, and no side's or field's
//! condition answers it, so only the Pokémon's own handlers are collected. Showdown lets
//! a handler stop the switch, but none in Champions does.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{Handler, PokemonId, StepError};

/// What an effect does as its holder is about to switch out, called with the holder.
/// Showdown gives no `SwitchOut` handler in Champions a priority, so every one has 0.
pub(crate) type SwitchOut = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

/// Runs the `SwitchOut` event for a Pokémon about to leave the field with HP left.
///
/// # Errors
///
/// If a handler returns one, or two handlers tie, which no ported ones can.
pub(crate) fn run(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    let hook = |hooks: &Hooks| hooks.switch_out.map(|run| (0, run));
    let found = event_runner::on_pokemon(battle, pokemon, Handler::SwitchOut, hook);
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, pokemon)?;
        Ok(ControlFlow::Continue(()))
    })
}
