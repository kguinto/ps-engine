//! Conversion 2: its user becomes a type, picked at random, that resists the last move
//! its target set out to use.
//!
//! Its `onHit` reads the type that move had as it was used, after `ModifyType`
//! (Showdown's `lastMoveUsed`, `last_move.rs`), and fails, `-fail` at the user with
//! `[still]`, if the target hasn't used one since it came in. It lists every type, in
//! the order of Showdown's type chart (`type_chart::ALL`), that the user doesn't have
//! already, an added one included, and that resists the move's type or is immune to
//! it; it fails if there are none, as for Struggle, which is typeless. Otherwise it
//! picks one, each as likely, as Showdown's `sample` does: a roll named after the use of
//! the move, `t3:p1a:conversion2:type`, listing them all, whose default is the first.
//! The user's types become that one alone (`set_type.rs`), taking away any type added,
//! and it says so: `-start|p1a: Porygon2|typechange|Steel`.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::pokemon_types::PokemonType;
use crate::type_chart;
use crate::{Effect, EffectMoment, Moment, MoveId, Pick, Question, RollId, RollValue};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let Some(last) = battle.state.pokemon(target).last_move_used() else {
            return Ok(HitOutcome::Failed);
        };
        let Some(attacking) = last.kind else {
            return Ok(HitOutcome::Failed);
        };
        let has = battle.state.pokemon(user).types();
        let types: Vec<RollValue> = type_chart::ALL
            .into_iter()
            .filter(|&kind| {
                !has.contains(&kind) && type_chart::resists(battle.patch, attacking, kind)
            })
            .map(|kind| RollValue::Pick(Pick::Type(kind)))
            .collect();
        if types.is_empty() {
            return Ok(HitOutcome::Failed);
        }
        let position = battle
            .state
            .position(user)
            .expect("a Pokémon using a move is on the field");
        let effect = Effect::Move(MoveId::new("conversion2").expect("a move")).name();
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
            question: Question::Type,
        };
        let RollValue::Pick(Pick::Type(kind)) = battle.dice.sample(name, &types)? else {
            unreachable!("only types are listed");
        };
        battle.set_type(user, vec![PokemonType::Typed(kind)]);
        battle.say_types(user, None);
        Ok(HitOutcome::Did)
    },
};
