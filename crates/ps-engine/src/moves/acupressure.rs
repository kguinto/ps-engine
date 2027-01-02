//! Acupressure: raises one of its target's stats by two stages, picked at random.
//!
//! It's aimed at its user or the Pokémon next to it on its side. Its `onHit` picks from
//! the target's stats below +6, accuracy and evasion among them, in Showdown's order,
//! each as likely, and fails if there are none. The pick is a roll named after the use
//! of the move, `t3:p1a:acupressure:stat`, listing every stat that could be picked, and
//! the default is the first. The raise is the move's own change, from its user:
//! `-boost|p1a: Medicham|spe|2`.

use super::MoveHooks;
use crate::boosts::Boosts;
use crate::moves::HitOutcome;
use crate::{BoostStat, Effect, EffectMoment, Moment, MoveId, Pick, Question, RollId, RollValue};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let boosts = *battle.state.pokemon(target).boosts();
        let stats: Vec<RollValue> = Boosts::STATS
            .into_iter()
            .filter(|&stat| boosts.get(stat) < 6)
            .map(|stat| RollValue::Pick(Pick::Stat(stat)))
            .collect();
        if stats.is_empty() {
            return Ok(HitOutcome::Failed);
        }
        let position = battle
            .state
            .position(user)
            .expect("a Pokémon using a move is on the field");
        let acupressure = Effect::Move(MoveId::new("acupressure").expect("a move"));
        let effect = acupressure.name();
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position,
                effect,
                target: None,
                hit: None,
                stage: None,
            }),
            // Named after this use of the move, which is already counted.
            occurrence: battle.next_use(position, effect) - 1,
            question: Question::Stat,
        };
        let RollValue::Pick(Pick::Stat(stat)) = battle.dice.sample(name, &stats)? else {
            unreachable!("only stats are listed");
        };
        let raise: [(BoostStat, i8); 1] = [(stat, 2)];
        battle.boost(target, &raise, Some(user), acupressure, false)?;
        Ok(HitOutcome::Did)
    },
};
