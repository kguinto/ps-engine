//! The `AfterSetStatus` event: what reacts once a status has started on a Pokémon, as
//! Showdown's `setStatus` runs it last, after the status's own `onStart`
//! (`set_status.rs`).
//!
//! Its handlers are the Pokémon's own effects' `onAfterSetStatus` ([`Hooks::after_set_status`]):
//! Synchronize passes the status back to whoever gave it, and Lum Berry is eaten, at
//! priority -1, so after Synchronize. Showdown would also ask allies', foes', the
//! source's and everyone's (`onAllyAfterSetStatus` and the like), but only Poison
//! Puppeteer has one of those, and it isn't in Champions. A Pokémon has one ability and
//! one item, and the ported handlers have different priorities, so none can tie and the
//! event has no roll name ([`Battle::run_untied_event`]). Showdown's `setStatus` returns
//! `false` if a handler does, but none ported returns anything.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{Effect, Handler, PokemonId, StatusId, StepError};

/// A status that has just started on a Pokémon.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StatusSet {
    /// The status.
    pub status: StatusId,
    /// The Pokémon it started on.
    pub target: PokemonId,
    /// Who gave it.
    pub source: PokemonId,
    /// What gave it: a move, an ability, an item or a side's condition.
    pub effect: Effect,
}

/// What an effect does once a status has started on its holder, and its priority: higher
/// goes first. Showdown's `onAfterSetStatus`.
#[derive(Clone, Copy)]
pub(crate) struct AfterSetStatus {
    /// Showdown's `onAfterSetStatusPriority`.
    pub priority: i8,
    /// Called with the effect's holder and the status that started.
    pub run: fn(&mut Battle<'_>, PokemonId, &StatusSet) -> Result<(), StepError>,
}

impl Battle<'_> {
    /// Runs the `AfterSetStatus` event for a status that has just started.
    ///
    /// # Errors
    ///
    /// If a handler returns one, as Synchronize can through the status it passes on.
    pub(crate) fn after_set_status(&mut self, set: &StatusSet) -> Result<(), StepError> {
        let found = event_runner::on_pokemon(
            self,
            set.target,
            Handler::AfterSetStatus,
            |hooks: &Hooks| hooks.after_set_status.map(|hook| (hook.priority, hook.run)),
        );
        self.run_untied_event(found, |battle, handler| {
            (handler.hook)(battle, set.target, set)?;
            Ok(ControlFlow::Continue(()))
        })
    }
}
