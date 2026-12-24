//! The `TryHeal` event: how much a Pokémon's effects let it be healed, as Showdown's
//! `runEvent('TryHeal')` in `heal`, before it checks whether the Pokémon can be healed
//! at all. A berry asks it too, before it's eaten (`onTryEatItem`), to see whether it
//! could heal.
//!
//! The event runner (`event_runner.rs`) collects the handlers of the Pokémon to be
//! healed (`onTryHeal`, from its status, conditions, ability, item and slot's
//! conditions), its side's conditions' and the field's. Showdown finds the Pokémon's own
//! only while it, or whoever heals it, is on the field. Each can change the amount by a
//! multiplier, chained as Showdown's `chainModify` and applied once at the end. Showdown
//! also asks foes and allies (`onFoeTryHeal`, `onAllyTryHeal`) and the healer
//! (`onSourceTryHeal`); no ported effect has those, and a battle stops before one that
//! isn't ported can come in (`effects.rs`). Only one ported handler answers, on the
//! Pokémon itself, so none can tie, and the event has no roll name
//! ([`Battle::run_untied_event`]).

use std::ops::ControlFlow;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{Handler, PokemonId, StepError};

impl Battle<'_> {
    /// Runs the `TryHeal` event for healing `target` by `amount`, from `source`, and
    /// gives the amount its handlers let through.
    ///
    /// # Errors
    ///
    /// If a handler returns one, or two handlers tie, which none ported can.
    pub(crate) fn try_heal(
        &mut self,
        target: PokemonId,
        source: Option<PokemonId>,
        by: HealedBy,
        amount: u32,
    ) -> Result<u32, StepError> {
        let hook = |hooks: &Hooks| hooks.try_heal.map(|hook| (hook.priority, hook.run));
        let on_field = |battle: &Self, id: Option<PokemonId>| {
            id.is_some_and(|id| battle.state.position(id).is_some())
        };
        let mut found = Vec::new();
        if on_field(self, Some(target)) || on_field(self, source) {
            found = event_runner::on_pokemon(self, target, Handler::TryHeal, hook);
        }
        found.extend(event_runner::on_side(
            &self.state,
            target.side,
            Handler::TryHeal,
            hook,
        ));
        found.extend(event_runner::on_field(&self.state, Handler::TryHeal, hook));
        let mut modifier = Modifier::ONE;
        self.run_untied_event(found, |battle, handler| {
            if let Some(next) = (handler.hook)(battle, target, by)? {
                modifier = modifier.chain(next);
            }
            Ok(ControlFlow::Continue(()))
        })?;
        Ok(modifier.apply(amount))
    }
}
