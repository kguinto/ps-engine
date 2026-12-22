//! Paralysis, the status condition (`par`), as Champions has it.
//!
//! A paralysed Pokémon's Speed is halved (`speed.rs`), and before each move it rolls 1
//! in 8 to be stopped: Champions' chance, where Showdown's other formats use 1 in 4.
//! A stopped move isn't used at all: no PP is taken and nothing reacts to it having
//! been used. Electric types can't be paralysed (`type_chart.rs`).
//!
//! The roll is named after the Pokémon's position and the condition, numbered by how
//! many times that position has rolled for it this turn: `t3:p1a:par:stopped`.

use crate::battle::Battle;
use crate::id::status_condition;
use crate::{
    Arg, EffectMoment, LineKind, Moment, PokemonId, Position, Question, RollId, StatusId, StepError,
};

/// Rolls for whether paralysis stops a Pokémon's move, as Showdown's `onBeforeMove`
/// for it, and says so if it does.
///
/// # Errors
///
/// If the roll can't be made.
pub(crate) fn stops_move(
    battle: &mut Battle<'_>,
    user: PokemonId,
    position: Position,
) -> Result<bool, StepError> {
    if battle.state.pokemon(user).status() != Some(StatusId::Par) {
        return Ok(false);
    }
    let condition = status_condition(StatusId::Par);
    let effect = crate::Effect::Condition(condition).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect,
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence: battle.count_use(position, effect),
        question: Question::Stopped,
    };
    if !battle.dice.chance(name, 1, 8)? {
        return Ok(false);
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Text(condition.as_str().into()),
    ];
    battle.add(LineKind::Cant, args);
    Ok(true)
}
