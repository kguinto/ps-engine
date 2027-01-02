//! Ally Switch: its user swaps places with its partner.
//!
//! Before it acts, as its `onPrepareHit`, it starts a condition on its user that counts
//! uses in a row, much as Protect's counter does (`conditions/stall.rs`), but a counter
//! of its own, and with no need for anyone still to act this turn. The first use starts
//! it, with odds of 1 in 3 against the next. Used again while it's there, its user rolls
//! against the odds (`t2:p1a:allyswitch:works`): if the roll fails, the condition goes
//! and the move fails with a plain `-fail|p1a: Alakazam` and `[still]`; if not, the odds
//! triple, up to 1 in 729. Either way it lasts 2 turns from then, this one included,
//! counting down at the end of each, so it's gone if a turn passes without Ally Switch.
//!
//! Then it fails, `-fail|p1a: Alakazam|move: Ally Switch` with `[still]`, in singles, or
//! if the partner's place is empty or its partner has fainted. Neither is counted as a
//! failure (Showdown's `NOT_FAIL`). Otherwise the two swap places (`swap_position.rs`).
//!
//! It also holds the state struct [`AllySwitch`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use serde::{Deserialize, Serialize};

use super::{MoveHooks, Usable};
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::{
    Arg, Effect, EffectMoment, GameType, LineKind, Moment, MoveId, PokemonId, Position, Question,
    RollId, Slot, StepError, Tag, Visibility,
};

/// What the condition does beyond the odds: it lasts a number of turns.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
};

/// How many turns the condition lasts, this one included.
const TURNS: u8 = 2;

/// The odds against the next use working, at most: Showdown's `counterMax`.
const MAX: u16 = 729;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let Some(from) = battle.state.position(user) else {
            return Ok(HitOutcome::Did);
        };
        let to = Position::new(from.side, other(from.slot));
        let partner = battle
            .state
            .at(to)
            .filter(|&partner| battle.state.pokemon(partner).hp() > 0);
        match partner {
            Some(partner) if battle.state.game_type() == GameType::Doubles => {
                battle.swap_position(user, partner)?;
            }
            _ => {
                let effect = Effect::Move(id());
                let args = vec![battle.pokemon_arg(user), Arg::Effect(effect)];
                battle.add(LineKind::Fail, args);
                battle.attr_last_move(Tag::Still, None)?;
            }
        }
        Ok(HitOutcome::Did)
    },
};

/// The move.
fn id() -> MoveId {
    MoveId::new("allyswitch").expect("Ally Switch is a move")
}

/// The other slot of a side in doubles.
const fn other(slot: Slot) -> Slot {
    match slot {
        Slot::A => Slot::B,
        Slot::B => Slot::A,
    }
}

/// Its `onPrepareHit`: starts the condition, or, if it's there, rolls against its odds,
/// which triple if the roll succeeds; if it fails, the condition goes and so does the
/// move.
///
/// # Errors
///
/// If the roll can't be made.
pub(crate) fn prepare_hit(
    battle: &mut Battle<'_>,
    user: PokemonId,
    _: &mut Usable,
    _: Option<PokemonId>,
    occurrence: u8,
) -> Result<bool, StepError> {
    let Some(&AllySwitch { counter }) = battle.state.pokemon(user).volatiles().get::<AllySwitch>()
    else {
        let started = Volatile::AllySwitch(AllySwitch { counter: 3 });
        battle.start_volatile(user, started, Some(TURNS));
        return Ok(true);
    };
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: Effect::Move(id()).name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question: Question::Works,
    };
    if !battle.dice.chance(name, 1, u32::from(counter.max(1)))? {
        battle.remove_condition(At::Volatile(user, "allyswitch"));
        return Ok(false);
    }
    let counter = if counter < MAX { counter * 3 } else { counter };
    let restarted = Volatile::AllySwitch(AllySwitch { counter });
    battle.restart_volatile(user, restarted, Some(TURNS));
    Ok(true)
}

/// The state kept for Ally Switch used in a row: the odds against the next one working,
/// as Showdown's `effectState.counter`. It works 1 time in `counter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AllySwitch {
    /// 3 after one use, tripled with each use after, up to 729.
    pub counter: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::ConditionKind;

    #[test]
    fn saved_with_showdowns_id() {
        let volatile = Volatile::AllySwitch(AllySwitch { counter: 9 });
        let json = serde_json::to_value(&volatile).unwrap();
        assert_eq!(json["id"], "allyswitch");
        assert_eq!(volatile.effect().name().as_str(), volatile.id());
        assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
    }
}
