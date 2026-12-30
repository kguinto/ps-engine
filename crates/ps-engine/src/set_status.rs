//! Giving a Pokémon a status, and curing it: Showdown's `setStatus`, `trySetStatus` and
//! `cureStatus`.
//!
//! A status starts only on a Pokémon on the field with HP left. One that has the status
//! already fails, as does one whose type can't have it (`type_chart.rs`) or that an
//! effect makes immune, as the sun to freezing (the `Immunity` event,
//! `status_immunity.rs`), unless it's poison from a Pokémon with Corrosion. Then effects
//! may stop it (`status_guards.rs`): Insomnia, Sweet Veil, Safeguard and the terrains.
//! Showdown says why only for some causes: one that names a status, as a status move
//! such as Will-O-Wisp does, is told it failed or the target is immune, where a side
//! effect is told nothing. Synchronize passes a status on dressed up as such a move.
//! Then the status starts (`state/writes/status.rs`) and its `onStart` runs alone, as
//! Showdown's `singleEvent`: it says so, naming the ability that gave it, the orb, or for
//! sleep the move, and sleep then rolls for how long it lasts and freeze sets how long
//! it can last, from their hook tables (`conditions/sleep.rs`, `conditions/freeze.rs`).
//! Last, the effects that react to it run (`AfterSetStatus`, `after_set_status.rs`), as
//! Lum Berry is eaten.
//!
//! `trySetStatus`, which most causes use, gives a Pokémon that has a status the same one
//! again, so that it fails as having it already. Rest uses `setStatus`, which replaces a
//! different status.
//!
//! Each attempt says how it went as Showdown's return values do, which decide whether a
//! move that tried says `-fail` ([`Outcome`]).

use ps_data::Move;

use crate::after_set_status::StatusSet;
use crate::battle::Battle;
use crate::conditions::{ConditionKind, Status};
use crate::id::status_condition;
use crate::moves::{banefulbunker, beakblast};
use crate::status_guards::Refusal;
use crate::status_immunity::{self, ImmunityTo};
use crate::trace::Bearer;
use crate::type_chart;
use crate::{Arg, Effect, Handler, LineKind, PokemonId, StatusId, StepError, Tag};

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

/// What gives a status, as `setStatus` sees it.
#[derive(Clone, Copy)]
struct Cause {
    /// The effect.
    effect: Effect,
    /// The status it names, as Showdown's `(effect as Move).status` ([`Attempt::named`](crate::status_guards::Attempt::named)).
    named: Option<StatusId>,
    /// Whether sleep's line names the move `effect` is, if it's a move.
    names_move: bool,
}

impl Cause {
    /// An effect as itself: it names a status only if it's a status move.
    fn of(battle: &Battle<'_>, effect: Effect, names_move: bool) -> Self {
        Self {
            effect,
            named: move_status(battle, effect),
            names_move,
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
/// effects that stop a status say so. A side's condition named after the move that set
/// it, as Toxic Spikes poisoning a Pokémon coming in, is a condition to Showdown, not a
/// move, nor is Baneful Bunker's condition poisoning before patch 2026.9.9
/// (`moves/banefulbunker.rs`), nor Beak Blast's condition burning
/// (`moves/beakblast.rs`). Showdown asks the move in use, so side effects added to it
/// count, as Fling's from the item it throws.
pub(crate) fn plain_move(battle: &Battle<'_>, effect: Effect) -> bool {
    let added = battle
        .active_move
        .is_some_and(|active| active.secondaries_added && effect == Effect::Move(active.id));
    !added
        && !banefulbunker::poisons_as_condition(battle, effect)
        && !beakblast::burns_as_condition(effect)
        && move_data(battle, effect).is_some_and(|data| {
            data.secondary.is_none() && data.secondaries.is_none() && data.side_condition.is_none()
        })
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
    /// If something that would stop the status is unported, or a roll can't be made.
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

    /// Gives a Pokémon a status as Synchronize passes one on, as Showdown's
    /// `trySetStatus` with an effect that it dresses up as a move giving `status`: so the
    /// effects that stop a status say so as they would for a status move such as
    /// Will-O-Wisp, and a target that has a different status already gets `-fail` for
    /// `source`, with `[still]` on the last move line. The `-status` line names no cause.
    ///
    /// # Errors
    ///
    /// If something that would stop the status is unported, or a roll can't be made.
    pub(crate) fn try_set_status_naming(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Outcome, StepError> {
        let started = self.state.pokemon(target).status().unwrap_or(status);
        let cause = Cause {
            effect,
            named: Some(status),
            names_move: false,
        };
        self.start_status_or_fail(target, started, source, cause)
    }

    /// Gives a Pokémon a status as a side effect's own code does, such as Dire Claw's, as
    /// Showdown's `trySetStatus` with no effect named: Showdown takes the side effect
    /// itself as the cause, which isn't a move, so sleep's line doesn't name `effect`,
    /// the move it belongs to.
    ///
    /// # Errors
    ///
    /// If something that would stop the status is unported, or a roll can't be made.
    pub(crate) fn try_set_status_by_code(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Outcome, StepError> {
        let status = self.state.pokemon(target).status().unwrap_or(status);
        let cause = Cause::of(self, effect, false);
        self.start_status_or_fail(target, status, source, cause)
    }

    /// Gives a Pokémon a status, as Showdown's `setStatus`, in place of any other it has.
    /// `source` gave it, by `effect`.
    ///
    /// # Errors
    ///
    /// If something that would stop the status is unported, or a roll can't be made.
    pub(crate) fn set_status(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Outcome, StepError> {
        let cause = Cause::of(self, effect, true);
        self.start_status_or_fail(target, status, source, cause)
    }

    /// Showdown's `setStatus`, given by `cause`.
    fn start_status_or_fail(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        cause: Cause,
    ) -> Result<Outcome, StepError> {
        let pokemon = self.state.pokemon(target);
        // Showdown gives no status to a Pokémon off the field, or one Revival Blessing
        // brought back that isn't active yet (`Battle::inactive_in_slot`).
        if pokemon.hp() == 0
            || self.state.position(target).is_none()
            || self.inactive_in_slot.contains(&target)
        {
            return Ok(Outcome::Failed);
        }
        let Cause {
            effect,
            named: by_move,
            names_move,
        } = cause;
        let text = |status| Arg::Text(status_condition(status).as_str().into());
        if pokemon.status() == Some(status) {
            if by_move == Some(status) {
                let args = vec![self.pokemon_arg(target), text(status)];
                self.add(LineKind::Fail, args);
            } else if by_move.is_some() {
                self.add_fail(source);
                self.attr_last_move(Tag::Still, None)?;
            }
            return Ok(Outcome::Failed);
        }
        // Showdown asks about toxic as plain poison.
        let poison = matches!(status, StatusId::Psn | StatusId::Tox);
        let asked = if poison { StatusId::Psn } else { status };
        let corrodes = poison && self.corrodes(source);
        if !corrodes
            && (type_chart::immune_to_status(status, &pokemon.types())
                || status_immunity::made_immune(self, target, ImmunityTo::Status(asked))?)
        {
            if by_move.is_some() {
                self.add_immune(target);
            }
            return Ok(Outcome::Failed);
        }
        if let Some(refusal) = self.status_refused(target, status, source, effect, by_move)? {
            return Ok(refusal.into());
        }
        let started = Status::starting(status);
        self.start_status(target, started);
        // The status's `onStart`, which Showdown runs alone (`singleEvent`): every
        // status's says it started, and sleep's and freeze's then set how long they last,
        // from their hook tables.
        let more = started.events().status_start;
        self.run_single_event(
            started.effect(),
            Bearer::Pokemon(target),
            Handler::Start,
            |battle| {
                battle.say_status_started(target, started, source, effect, names_move);
                more.map_or(Ok(()), |hook| (hook.run)(battle, target))
            },
        )?;
        self.after_set_status(&StatusSet {
            status,
            target,
            source,
            effect,
        })?;
        Ok(Outcome::Started)
    }

    /// Whether a Pokémon poisons with Corrosion, which lets it poison anyone, even a
    /// Poison or Steel type: Showdown skips every immunity to poison then, asking
    /// `hasAbility`, which a Pokémon that has fainted or left the field doesn't pass.
    fn corrodes(&self, source: PokemonId) -> bool {
        self.state.position(source).is_some()
            && self.state.pokemon(source).hp() > 0
            && self.has_ability(source, "corrosion")
    }

    /// Cures a Pokémon's status, saying so, as Showdown's `cureStatus`: `[msg]` is its
    /// own message, as on waking up. Says whether it had one to cure.
    pub(crate) fn cure_status(&mut self, pokemon: PokemonId) -> bool {
        let holder = self.state.pokemon(pokemon);
        let Some(status) = holder.status() else {
            return false;
        };
        if holder.hp() == 0 {
            return false;
        }
        let args = vec![
            self.pokemon_arg(pokemon),
            Arg::Text(status_condition(status).as_str().into()),
            Arg::Tag(Tag::Msg, None),
        ];
        self.add(LineKind::CureStatus, args);
        self.clear_status(pokemon);
        true
    }

    /// The `-status` line, as each status's `onStart` writes it: naming the ability that
    /// gave it and whose it was, or for sleep the move that did, if `names_move`.
    fn say_status_started(
        &mut self,
        target: PokemonId,
        status: Status,
        source: PokemonId,
        effect: Effect,
        names_move: bool,
    ) {
        let mut args = vec![self.pokemon_arg(target), Arg::Text(status.id().into())];
        match effect {
            // Synchronize's stand-in for a move isn't an ability to Showdown.
            Effect::Ability(id) if id.as_str() != "synchronize" => {
                args.push(Arg::from_effect(effect));
                let of = self.pokemon_arg(source);
                args.push(Arg::of(of));
            }
            Effect::Move(_) if names_move && matches!(status, Status::Sleep(_)) => {
                args.push(Arg::from_effect(effect));
            }
            // Burn's and toxic's `onStart` name the orb that gives them.
            Effect::Item(id)
                if matches!(
                    (id.as_str(), status),
                    ("flameorb", Status::Burn(_)) | ("toxicorb", Status::Toxic(_))
                ) =>
            {
                args.push(Arg::from_effect(effect));
            }
            _ => {}
        }
        self.add(LineKind::Status, args);
    }
}
