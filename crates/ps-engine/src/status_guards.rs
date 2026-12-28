//! The effects that can stop a status, or a condition on a Pokémon, from starting:
//! Showdown's `SetStatus` and `TryAddVolatile` events, run through the event runner
//! (`event_runner.rs`).
//!
//! Each asks, as Showdown's `findEventHandlers` finds them: the effects of the Pokémon it
//! would start on (`onSetStatus`, `onTryAddVolatile`: [`Hooks::set_status`],
//! [`Hooks::try_add_volatile`]), those of that Pokémon and its allies for allies
//! (`onAllySetStatus`, `onAllyTryAddVolatile`), those of everyone on the field with HP
//! left for anyone (`onAnySetStatus`, [`Hooks::any_set_status`]), as Uproar's condition
//! keeps everyone awake (`moves/uproar.rs`), the conditions on its side, such as
//! Safeguard (`moves/safeguard.rs`), and the field's, such as Electric and Misty Terrain
//! (`conditions/terrain.rs`). No effect in Champions has an `onFoe…` or `onSource…`
//! handler for either, nor an `onAnyTryAddVolatile`, so they aren't asked. None has a
//! priority, so they go by their holders' recorded speed: a side and the field have
//! none, so they come after every Pokémon, the terrain first, with its sub-order of 0,
//! then a side's condition, with 4. So Uproar says a Pokémon can't fall asleep before
//! Electric Terrain would.
//! The first that refuses ends the event, as Showdown's `runEvent` stops at the first
//! `false` or `null`. Each says why only for some causes, written beside it, and refuses
//! either loudly or quietly ([`Refusal`]), which decides whether a move that tried says
//! `-fail`.
//!
//! Two handlers of the same speed tie, which Showdown shuffles whether or not either
//! would refuse, as Insomnia and an ally's Sweet Veil do. The tie is rolled, named after
//! the Pokémon and what would start on it, counted each time it's asked in the turn:
//! `t3:p2a:slp:set-status:effect-order`, `t3:p2a:yawn:try-add-volatile:effect-order`.
//! The harness gives Showdown's shuffle the same names (`names.ts`).

use std::borrow::Cow;
use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::id::status_condition;
use crate::trace::Bearer;
use crate::{
    Effect, EffectMoment, EffectName, Handler, Moment, MoveId, PokemonId, Question, Stage,
    StatusId, StepError,
};

/// How an effect stopped something starting: Showdown's `false` or `null`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// `false`.
    Loud,
    /// `null`.
    Quiet,
}

/// What's about to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Starting {
    /// A status.
    Status(StatusId),
    /// A condition on a Pokémon, by Showdown's id, such as `confusion`.
    Volatile(&'static str),
}

/// Something about to start on a Pokémon.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Attempt {
    /// What's starting.
    pub what: Starting,
    /// The Pokémon it would start on.
    pub target: PokemonId,
    /// Who's starting it.
    pub source: PokemonId,
    /// What's starting it: a move, an ability or a condition such as Yawn's.
    pub effect: Effect,
    /// The status `effect` names, as Showdown's `(effect as Move).status`, which decides
    /// whether some effects that stop a status say so: a status move's, such as Thunder
    /// Wave's, or the status Synchronize passes on, which Showdown dresses up as a move
    /// that gives it. `None` for a condition.
    pub named: Option<StatusId>,
}

impl Attempt {
    /// Whether it's Yawn's condition that's starting it, as Yawn's drowsiness ends.
    pub(crate) fn by_yawn(&self) -> bool {
        self.effect == Effect::Move(MoveId::new("yawn").expect("a move"))
    }
}

/// What an effect does as something is about to start on a Pokémon, called with the
/// effect's holder: it says whether it refuses, having said why if it does. Showdown gives
/// no `SetStatus` or `TryAddVolatile` handler in Champions a priority, so every one has 0.
pub(crate) type Guard = fn(&mut Battle<'_>, Bearer, &Attempt) -> Result<Option<Refusal>, StepError>;

impl Battle<'_> {
    /// Whether something stops a status starting. `named` is the status `effect` names,
    /// as [`Attempt::named`].
    ///
    /// # Errors
    ///
    /// If a handler returns one, or a roll can't be made.
    pub(crate) fn status_refused(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
        named: Option<StatusId>,
    ) -> Result<Option<Refusal>, StepError> {
        let attempt = Attempt {
            what: Starting::Status(status),
            target,
            source,
            effect,
            named,
        };
        self.refused(&attempt)
    }

    /// Whether something stops a condition starting on a Pokémon.
    ///
    /// # Errors
    ///
    /// If a handler returns one, or a roll can't be made.
    pub(crate) fn volatile_refused(
        &mut self,
        target: PokemonId,
        id: &'static str,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Option<Refusal>, StepError> {
        let attempt = Attempt {
            what: Starting::Volatile(id),
            target,
            source,
            effect,
            named: None,
        };
        self.refused(&attempt)
    }

    fn refused(&mut self, attempt: &Attempt) -> Result<Option<Refusal>, StepError> {
        let target = attempt.target;
        // No Champions battle gets here off the field: a status to a Pokémon off the field
        // fails before this (`set_status.rs`), and a condition starts only on a move's
        // user or targets, or on an attacker that's still in (Cute Charm, Cursed Body,
        // Perish Body...).
        let Some(position) = self.state.position(target) else {
            return Err(StepError::Unported(Cow::Borrowed(
                "a status or condition starting on a Pokémon not on the field",
            )));
        };
        let status = matches!(attempt.what, Starting::Status(_));
        let (what, stage, own, ally) = match attempt.what {
            Starting::Status(id) => (
                Effect::Condition(status_condition(id)).name(),
                Stage::SetStatus,
                Handler::SetStatus,
                Handler::AllySetStatus,
            ),
            Starting::Volatile(id) => (
                EffectName::new(id).expect("a condition"),
                Stage::TryAddVolatile,
                Handler::TryAddVolatile,
                Handler::AllyTryAddVolatile,
            ),
        };
        let hook = move |hooks: &Hooks| {
            let guard = if status {
                hooks.set_status
            } else {
                hooks.try_add_volatile
            };
            guard.map(|guard| (0, guard))
        };
        let ally_hook = move |hooks: &Hooks| {
            let guard = if status {
                hooks.ally_set_status
            } else {
                hooks.ally_try_add_volatile
            };
            guard.map(|guard| (0, guard))
        };
        let any_hook = move |hooks: &Hooks| {
            hooks
                .any_set_status
                .filter(|_| status)
                .map(|guard| (0, guard))
        };
        let mut found = event_runner::on_pokemon(self, target, own, hook);
        for holder in self.allies_and_self(target) {
            found.extend(event_runner::on_pokemon(self, holder, ally, ally_hook));
        }
        for (_, holder) in self.state.active() {
            if self.state.pokemon(holder).hp() > 0 {
                found.extend(event_runner::on_pokemon(
                    self,
                    holder,
                    Handler::AnySetStatus,
                    any_hook,
                ));
            }
        }
        found.extend(event_runner::on_side(&self.state, target.side, own, hook));
        found.extend(event_runner::on_field(&self.state, own, hook));
        let moment = Moment::Effect(EffectMoment {
            user: position,
            effect: what,
            target: None,
            hit: None,
            stage: Some(stage),
        });
        let name = self.count_at(moment, Question::EffectOrder);
        let mut refusal = None;
        self.run_event(name, found, |battle, handler| {
            refusal = (handler.hook)(battle, handler.holder, attempt)?;
            Ok(if refusal.is_some() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            })
        })?;
        Ok(refusal)
    }

    /// The Pokémon on the field on a Pokémon's side with HP left, itself among them:
    /// Showdown's `alliesAndSelf`.
    pub(crate) fn allies_and_self(&self, pokemon: PokemonId) -> Vec<PokemonId> {
        self.state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side == pokemon.side && self.state.pokemon(*id).hp() > 0)
            .collect()
    }
}
