//! Sleep Talk: while its user is asleep, it uses one of its user's other moves, picked at
//! random.
//!
//! Its data marks it `sleepUsable`, so sleep says `cant|p1a: Snorlax|slp` and lets it go
//! on (`conditions/sleep.rs`). Its `onTry`, as Snore's, then fails it loudly if its user
//! isn't asleep (`moves/snore.rs`). On hitting its user, it picks among its user's moves
//! all but those it can't call: itself and the others marked `nosleeptalk`, and the
//! two-turn moves (`charge`). A move with no PP left, or disabled, can still be picked.
//! With none to pick it fails, `-fail|p1a: Snorlax` and `[still]`, with no roll.
//! Otherwise the pick is the roll `t3:p1a:sleeptalk:move`, each move as likely, and the
//! move is used from inside Sleep Talk (`called_move.rs`).

use crate::moves::HitOutcome;
use ps_data::MoveFlag;

use super::MoveHooks;
use crate::called_move;
use crate::status_guards::Refusal;
use crate::{Effect, EffectMoment, Moment, MoveId, Pick, Question, RollId, RollValue, StatusId};

/// Sleep Talk's id.
fn id() -> MoveId {
    MoveId::new("sleeptalk").expect("a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let asleep = battle.state.pokemon(user).status() == Some(StatusId::Slp);
        (!asleep).then_some(Refusal::Loud)
    }),
    try_hit: None,
    hit: |battle, user, _| {
        let callable: Vec<RollValue> = battle
            .state
            .pokemon(user)
            .moves()
            .iter()
            .filter(|slot| {
                let flags = &battle.patch.moves[slot.id.as_str()].flags;
                !flags.contains(&MoveFlag::Nosleeptalk) && !flags.contains(&MoveFlag::Charge)
            })
            .map(|slot| RollValue::Pick(Pick::Move(slot.id)))
            .collect();
        if callable.is_empty() {
            return Ok(HitOutcome::Failed);
        }
        let position = battle
            .state
            .position(user)
            .expect("a Pokémon using a move is on the field");
        let effect = Effect::Move(id()).name();
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position,
                effect,
                target: None,
                hit: None,
                stage: None,
            }),
            // Named after this use of Sleep Talk, which is already counted.
            occurrence: battle.next_use(position, effect) - 1,
            question: Question::Move,
        };
        let RollValue::Pick(Pick::Move(called)) = battle.dice.sample(name, &callable)? else {
            unreachable!("only moves are listed");
        };
        called_move::use_from(battle, user, called, id())?;
        Ok(HitOutcome::Did)
    },
};
