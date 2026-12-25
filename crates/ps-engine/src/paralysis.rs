//! Paralysis, the status condition (`par`), as Champions has it.
//!
//! A paralyzed Pokémon's Speed is halved, as Showdown's `onModifySpe` (`speed.rs`): at
//! priority −101, after every other effect, it applies their multipliers itself, then
//! halves the result, rounding down. Showdown skips the halving for Quick Feet, which
//! raises Speed instead (`effects/abilities/quickfeet.rs`).
//!
//! Before each move it rolls 1 in 8 to be stopped: Champions' chance, where Showdown's
//! other formats use 1 in 4. A stopped move isn't used at all: no PP is taken and
//! nothing reacts to it having been used. Electric types can't be paralyzed
//! (`type_chart.rs`).
//!
//! The roll is named after the Pokémon's position and the condition, numbered by how
//! many times that position has rolled for it this turn: `t3:p1a:par:stopped`.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::id::status_condition;
use crate::speed::ModifySpe;
use crate::{
    Arg, EffectMoment, Moment, PokemonId, Position, Question, RollId, StatusId, StepError,
};

/// What paralysis does at the moments the event runner runs.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: -101,
        run: |battle, holder, speed| {
            let applied = speed.apply_so_far();
            if !battle.has_ability(holder, "quickfeet") {
                speed.set(applied * 50 / 100);
            }
        },
    }),
    // Showdown's `onBeforeMovePriority` 1, which Champions' own handler inherits.
    before_move: Some(crate::move_checks::BeforeMove {
        priority: 1,
        run: |battle, _, user, _| {
            let position = battle
                .state
                .position(user)
                .expect("only a Pokémon on the field moves");
            Ok(!stops_move(battle, user, position)?)
        },
    }),
    ..Hooks::NONE
};

/// Rolls for whether paralysis stops a Pokémon's move, as Showdown's `onBeforeMove`
/// for it, and says so if it does.
///
/// # Errors
///
/// If the roll can't be made.
fn stops_move(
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
    battle.add_cant(user, Arg::Text(condition.as_str().into()));
    Ok(true)
}
