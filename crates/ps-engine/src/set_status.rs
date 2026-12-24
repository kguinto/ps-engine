//! Giving a Pokémon a status, and curing it: Showdown's `setStatus`, `trySetStatus` and
//! `cureStatus`.
//!
//! A status starts only on a Pokémon on the field with HP left. One that has the status
//! already fails, as does one whose type can't have it (`type_chart.rs`). Then effects
//! may stop it (`status_guards.rs`): Insomnia, Sweet Veil, Safeguard and the terrains.
//! Showdown says why only for some causes: a status move such as Will-O-Wisp is told it
//! failed or the target is immune, where a side effect is told nothing. Last, the status
//! starts (`conditions/status_operations.rs`) and says so, naming the ability that gave it, or for
//! sleep the move. Sleep then rolls for how long it lasts (`conditions/sleep.rs`).
//!
//! `trySetStatus`, which most causes use, gives a Pokémon that has a status the same one
//! again, so that it fails as having it already. Rest uses `setStatus`, which replaces a
//! different status.
//!
//! Each attempt says how it went as Showdown's return values do, which decide whether a
//! move that tried says `-fail` ([`Outcome`]).

use std::borrow::Cow;

use ps_data::Move;

use crate::battle::Battle;
use crate::conditions::{ConditionKind, Status};
use crate::id::status_condition;
use crate::status_guards::Refusal;
use crate::type_chart;
use crate::{Arg, Effect, LineKind, PokemonId, StatusId, StepError, Tag, conditions};

/// How trying to start a status or condition went: Showdown's `true`, `false` or `null`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It started.
    Started,
    /// It didn't, loudly: a move that tried and did nothing else says `-fail`.
    Failed,
    /// It didn't, and nothing more is said.
    Stopped,
}

impl From<Refusal> for Outcome {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Loud => Self::Failed,
            Refusal::Quiet => Self::Stopped,
        }
    }
}

/// The data of the move an effect is, if it's a move.
pub(crate) fn move_data(battle: &Battle<'_>, effect: Effect) -> Option<&'static Move> {
    match effect {
        Effect::Move(id) => Some(battle.patch.moves[id.as_str()]),
        _ => None,
    }
}

/// Whether an effect is a move with no side effects, such as Spore: Showdown's
/// `effect.effectType === 'Move' && !effect.secondaries`, which decides whether some
/// effects that stop a status say so.
pub(crate) fn plain_move(battle: &Battle<'_>, effect: Effect) -> bool {
    move_data(battle, effect)
        .is_some_and(|data| data.secondary.is_none() && data.secondaries.is_none())
}

/// The status a move's data gives, if the effect is such a move: Showdown's
/// `(effect as Move).status`.
pub(crate) fn move_status(battle: &Battle<'_>, effect: Effect) -> Option<StatusId> {
    move_data(battle, effect).and_then(|data| data.status)
}

impl Battle<'_> {
    /// Gives a Pokémon a status, as Showdown's `trySetStatus`: one that has a status
    /// already keeps it, and fails as having it.
    ///
    /// # Errors
    ///
    /// If the status isn't ported, or a roll can't be made.
    pub(crate) fn try_set_status(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Outcome, StepError> {
        let status = self.state.pokemon(target).status().unwrap_or(status);
        self.set_status(target, status, source, effect)
    }

    /// Gives a Pokémon a status, as Showdown's `setStatus`, in place of any other it has.
    /// `source` gave it, by `effect`.
    ///
    /// # Errors
    ///
    /// If the status isn't ported, or a roll can't be made.
    pub(crate) fn set_status(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Outcome, StepError> {
        let pokemon = self.state.pokemon(target);
        if pokemon.hp() == 0 || self.state.position(target).is_none() {
            return Ok(Outcome::Failed);
        }
        let by_move = move_status(self, effect);
        let text = |status| Arg::Text(status_condition(status).as_str().into());
        if pokemon.status() == Some(status) {
            if by_move == Some(status) {
                let args = vec![Arg::Pokemon(self.pokemon_ref(target)), text(status)];
                self.add(LineKind::Fail, args);
            } else if by_move.is_some() {
                self.add(LineKind::Fail, vec![Arg::Pokemon(self.pokemon_ref(source))]);
                self.attr_last_move(Tag::Still, None)?;
            }
            return Ok(Outcome::Failed);
        }
        if type_chart::immune_to_status(status, pokemon.types()) {
            if by_move.is_some() {
                let args = vec![Arg::Pokemon(self.pokemon_ref(target))];
                self.add(LineKind::Immune, args);
            }
            return Ok(Outcome::Failed);
        }
        if let Some(refusal) = self.status_refused(target, status, source, effect)? {
            return Ok(refusal.into());
        }
        let Some(started) = Status::starting(status) else {
            let name = status_condition(status);
            return Err(StepError::Unported(Cow::Owned(format!("status: {name}"))));
        };
        self.start_status(target, started);
        self.say_status_started(target, started, source, effect);
        if status == StatusId::Slp {
            conditions::sleep::start(self, target)?;
        }
        Ok(Outcome::Started)
    }

    /// Cures a Pokémon's status, saying so, as Showdown's `cureStatus`: `[msg]` is its
    /// own message, as on waking up.
    pub(crate) fn cure_status(&mut self, pokemon: PokemonId) {
        let holder = self.state.pokemon(pokemon);
        let Some(status) = holder.status() else {
            return;
        };
        if holder.hp() == 0 {
            return;
        }
        let args = vec![
            Arg::Pokemon(self.pokemon_ref(pokemon)),
            Arg::Text(status_condition(status).as_str().into()),
            Arg::Tag(Tag::Msg, None),
        ];
        self.add(LineKind::CureStatus, args);
        self.clear_status(pokemon);
    }

    /// The `-status` line, as each status's `onStart` writes it: naming the ability that
    /// gave it and whose it was, or for sleep the move that did.
    fn say_status_started(
        &mut self,
        target: PokemonId,
        status: Status,
        source: PokemonId,
        effect: Effect,
    ) {
        let mut args = vec![
            Arg::Pokemon(self.pokemon_ref(target)),
            Arg::Text(status.id().into()),
        ];
        match effect {
            Effect::Ability(_) => {
                args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))));
                let of = Arg::Pokemon(self.pokemon_ref(source));
                args.push(Arg::Tag(Tag::Of, Some(Box::new(of))));
            }
            Effect::Move(_) if matches!(status, Status::Sleep(_)) => {
                args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))));
            }
            _ => {}
        }
        self.add(LineKind::Status, args);
    }
}
