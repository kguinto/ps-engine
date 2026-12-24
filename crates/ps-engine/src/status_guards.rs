//! The effects that can stop a status, or a condition on a Pokémon, from starting:
//! Showdown's `SetStatus` and `TryAddVolatile` events.
//!
//! Showdown asks, in order: the abilities and items of the Pokémon it would start on
//! (`onSetStatus`, `onTryAddVolatile`) and of that Pokémon and its allies
//! (`onAllySetStatus`, `onAllyTryAddVolatile`), by their holders' recorded speed; then the
//! terrain; then the conditions on its side, such as Safeguard. Sides and the field have no
//! speed, so they come after every Pokémon. A terrain's sub-order is 0, as Showdown gives
//! none to effects of its kind, so it comes before a side's condition, whose sub-order is
//! 4. The first that refuses stops the rest. Of those the engine has: Insomnia and Sweet
//! Veil (`effects/abilities/`), Safeguard (`moves/safeguard.rs`), and Electric and Misty
//! Terrain, here, as Showdown keeps them in their moves' data.
//!
//! Two abilities that would refuse, on holders tied in speed, are shuffled by Showdown
//! with a number it doesn't name, so the engine stops there rather than guess which
//! speaks.
//!
//! Each says why only for some causes, written beside it, and refuses either loudly or
//! quietly ([`Refusal`]), which decides whether a move that tried says `-fail`.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::{ConditionKind, Terrain};
use crate::effects;
use crate::grounded::Grounded;
use crate::moves::safeguard;
use crate::set_status::{move_status, plain_move};
use crate::trace::Holding;
use crate::{Arg, Effect, Handler, LineKind, MoveId, PokemonId, StatusId, StepError};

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
}

impl Attempt {
    /// Whether it's sleep, or Yawn's drowsiness that leads to it.
    pub(crate) fn sleep_or_yawn(&self) -> bool {
        matches!(
            self.what,
            Starting::Status(StatusId::Slp) | Starting::Volatile("yawn")
        )
    }

    /// Whether it's Yawn's condition that's starting it, as Yawn's drowsiness ends.
    pub(crate) fn by_yawn(&self) -> bool {
        self.effect == Effect::Move(MoveId::new("yawn").expect("a move"))
    }
}

/// An ability's or item's answer to whether something may start.
#[derive(Clone, Copy)]
pub(crate) struct Guard {
    /// Whether it refuses, without saying anything, called with its holder.
    pub refuses: fn(&Battle<'_>, PokemonId, &Attempt) -> bool,
    /// Refuses, saying why if it does, called with its holder.
    pub refuse: fn(&mut Battle<'_>, PokemonId, &Attempt) -> Refusal,
}

impl Battle<'_> {
    /// Whether something stops a status starting.
    ///
    /// # Errors
    ///
    /// If two abilities that would stop it are tied, or a foe's Infiltrator would get past
    /// Safeguard.
    pub(crate) fn status_refused(
        &mut self,
        target: PokemonId,
        status: StatusId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<Option<Refusal>, StepError> {
        let attempt = Attempt {
            what: Starting::Status(status),
            target,
            source,
            effect,
        };
        self.refused(&attempt)
    }

    /// Whether something stops a condition starting on a Pokémon.
    ///
    /// # Errors
    ///
    /// If two abilities that would stop it are tied, or a foe's Infiltrator would get past
    /// Safeguard.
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
        };
        self.refused(&attempt)
    }

    fn refused(&mut self, attempt: &Attempt) -> Result<Option<Refusal>, StepError> {
        let status = matches!(attempt.what, Starting::Status(_));
        let (own, ally) = if status {
            (Handler::SetStatus, Handler::AllySetStatus)
        } else {
            (Handler::TryAddVolatile, Handler::AllyTryAddVolatile)
        };
        // The Pokémon's own effects, then those of it and its allies for allies.
        let mut found: Vec<(i32, PokemonId, Effect, Guard, Handler)> = Vec::new();
        let target = attempt.target;
        for (effect, hooks) in effects::of(self, target) {
            if let Some(guard) = hooks.stop_starting
                && (guard.refuses)(self, target, attempt)
            {
                let speed = self.state.pokemon(target).recorded_speed();
                found.push((speed, target, effect, guard, own));
            }
        }
        let allies: Vec<PokemonId> = self
            .state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side == target.side && self.state.pokemon(*id).hp() > 0)
            .collect();
        for holder in allies {
            for (effect, hooks) in effects::of(self, holder) {
                if let Some(guard) = hooks.ally_stop_starting
                    && (guard.refuses)(self, holder, attempt)
                {
                    let speed = self.state.pokemon(holder).recorded_speed();
                    found.push((speed, holder, effect, guard, ally));
                }
            }
        }
        found.sort_by_key(|(speed, ..)| -speed);
        if let [first, second, ..] = found.as_slice()
            && first.0 == second.0
        {
            return Err(StepError::Unported(Cow::Borrowed(
                "a speed tie between effects that would stop a status or condition",
            )));
        }
        if let Some(&(_, holder, effect, guard, handler)) = found.first() {
            self.trace_handler(effect, Holding::Pokemon(holder), handler);
            return Ok(Some((guard.refuse)(self, holder, attempt)));
        }
        if let Some(refusal) = self.terrain_refuses(attempt) {
            return Ok(Some(refusal));
        }
        safeguard::refuses(self, attempt)
    }

    /// Electric Terrain keeps sleep and Yawn off grounded Pokémon, and Misty Terrain
    /// every status and confusion. Each says so for a move with no side effects, or
    /// Yawn; Misty Terrain for a status move rather than any move. Neither works on a
    /// Pokémon in the middle of a two-turn move such as Bounce (`two_turn.rs`).
    fn terrain_refuses(&mut self, attempt: &Attempt) -> Option<Refusal> {
        let field = self.state.field();
        let electric = field.terrain_is(Terrain::ElectricTerrain);
        let misty = field.terrain_is(Terrain::MistyTerrain);
        if !(electric || misty)
            || self.grounded(attempt.target) != Grounded::Yes
            || crate::two_turn::semi_invulnerable(self.state.pokemon(attempt.target))
        {
            return None;
        }
        let terrain = if electric {
            Terrain::ElectricTerrain
        } else {
            Terrain::MistyTerrain
        };
        let (refusal, say) = match (terrain, attempt.what) {
            (Terrain::ElectricTerrain, Starting::Status(StatusId::Slp)) => (
                Refusal::Loud,
                attempt.by_yawn() || plain_move(self, attempt.effect),
            ),
            (Terrain::ElectricTerrain, Starting::Volatile("yawn")) => (Refusal::Quiet, true),
            (Terrain::MistyTerrain, Starting::Status(_)) => (
                Refusal::Loud,
                attempt.by_yawn() || move_status(self, attempt.effect).is_some(),
            ),
            (Terrain::MistyTerrain, Starting::Volatile("confusion")) => {
                (Refusal::Quiet, plain_move(self, attempt.effect))
            }
            _ => return None,
        };
        let effect = terrain.effect();
        let handler = if matches!(attempt.what, Starting::Status(_)) {
            Handler::SetStatus
        } else {
            Handler::TryAddVolatile
        };
        self.trace_handler(effect, Holding::Field, handler);
        if say {
            let args = vec![
                Arg::Pokemon(self.pokemon_ref(attempt.target)),
                Arg::Effect(effect),
            ];
            self.add(LineKind::Activate, args);
        }
        Some(refusal)
    }
}
