//! The `TryHeal` event: how much a Pokémon's effects let it be healed, as Showdown's
//! `runEvent('TryHeal')` in `heal`, before it checks whether the Pokémon can be healed
//! at all. A berry asks it too, before it's eaten (`onTryEatItem`), to see whether it
//! could heal.
//!
//! The event runner (`event_runner.rs`) collects the handlers of the Pokémon to be
//! healed (`onTryHeal`, from its status, conditions, ability, item and slot's
//! conditions), those of whoever heals it (`onSourceTryHeal`), as a draining move's
//! target's Liquid Ooze, and its side's conditions' and the field's. Showdown finds the
//! Pokémon's own only while it, or whoever heals it, is on the field. Each can change the
//! amount by a multiplier, chained as Showdown's `chainModify` and applied once at the
//! end, as Big Root does, or heal nothing at all, which ends the event, as Liquid Ooze
//! does. Showdown also asks foes and allies (`onFoeTryHeal`, `onAllyTryHeal`); no ported
//! effect has those, and a battle stops before one that isn't ported can come in
//! (`effects.rs`).
//!
//! Handlers at the same priority, such as a drainer's Ripen and its target's Liquid Ooze,
//! are put in order by the recorded speed of their holders, and a tie is settled by the
//! roll named after the Pokémon to be healed and what heals it, counted each time this
//! is asked: `t3:p1a:drain:try-heal:effect-order`.

use std::ops::ControlFlow;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::effects::{Hooks, TryHeal};
use crate::event_runner;
use crate::roll_name::Stage;
use crate::{EffectMoment, Handler, Moment, PokemonId, Question, StepError};

type TryHealRun = fn(&mut Battle<'_>, PokemonId, &Healing) -> Result<Option<HealChange>, StepError>;

/// A heal about to happen, as each `TryHeal` handler sees it.
pub(crate) struct Healing {
    /// Who is to be healed.
    pub target: PokemonId,
    /// What heals it.
    pub by: HealedBy,
    /// How much, as the handlers before have left it, before any multiplier.
    pub amount: u32,
}

/// How a `TryHeal` handler changes a heal.
pub(crate) enum HealChange {
    /// By a multiplier, chained with the others'.
    Chain(Modifier),
    /// It heals nothing, and no handler after this one is asked.
    Nothing,
}

impl Battle<'_> {
    /// Runs the `TryHeal` event for healing `target` by `amount`, from `source`, and
    /// gives the amount its handlers let through.
    ///
    /// # Errors
    ///
    /// If a handler returns one, or a tie's roll can't be made.
    pub(crate) fn try_heal(
        &mut self,
        target: PokemonId,
        source: Option<PokemonId>,
        by: HealedBy,
        amount: u32,
    ) -> Result<u32, StepError> {
        let hook = |hooks: &Hooks| {
            hooks
                .try_heal
                .map(|hook: TryHeal| (hook.priority, hook.run))
        };
        let on_field = |battle: &Self, id: Option<PokemonId>| {
            id.is_some_and(|id| battle.state.position(id).is_some())
        };
        let mut found = Vec::new();
        if on_field(self, Some(target)) || on_field(self, source) {
            found = event_runner::on_pokemon(self, target, Handler::TryHeal, hook);
        }
        if let Some(source) = source {
            found.extend(event_runner::on_pokemon(
                self,
                source,
                Handler::SourceTryHeal,
                |hooks| hooks.source_try_heal.map(|hook| (hook.priority, hook.run)),
            ));
        }
        found.extend(event_runner::on_side(
            &self.state,
            target.side,
            Handler::TryHeal,
            hook,
        ));
        found.extend(event_runner::on_field(&self.state, Handler::TryHeal, hook));
        let mut healing = Healing { target, by, amount };
        let mut modifier = Modifier::ONE;
        let run = |battle: &mut Self, handler: &event_runner::Found<TryHealRun>| {
            match (handler.hook)(battle, handler.pokemon().unwrap_or(target), &healing)? {
                Some(HealChange::Chain(next)) => modifier = modifier.chain(next),
                Some(HealChange::Nothing) => {
                    healing.amount = 0;
                    return Ok(ControlFlow::Break(()));
                }
                None => {}
            }
            Ok(ControlFlow::Continue(()))
        };
        match self.state.position(target) {
            Some(user) => {
                let moment = Moment::Effect(EffectMoment {
                    user,
                    effect: by.effect().name(),
                    target: None,
                    hit: None,
                    stage: Some(Stage::TryHeal),
                });
                let name = self.count_at(moment, Question::EffectOrder);
                self.run_event(name, found, run)?;
            }
            None => self.run_untied_event(found, run)?,
        }
        Ok(modifier.apply(healing.amount))
    }
}
