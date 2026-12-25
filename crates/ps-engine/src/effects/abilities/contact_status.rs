//! Not an ability: what the abilities that may give a status through contact share,
//! such as Static, which gives one to an attacker that touches its holder, and Poison
//! Touch, which gives one to a target its holder touches.
//!
//! Each roll is named after the ability's holder and the other Pokémon, as Showdown's
//! handler runs for the holder: `t3:p2a:static:p1a:activates`. A move makes contact if
//! its data says so; Protective Pads would stop that, but it isn't in Champions. Healer
//! names its roll for each ally the same way ([`roll_name`]).

use crate::battle::Battle;
use crate::damage::Hit;
use crate::{
    Effect, EffectMoment, Moment, PokemonId, Question, RollId, RollTarget, StatusId, StepError,
};
use ps_data::MoveFlag;

/// Whether a hit's move makes contact: Showdown's `checkMoveMakesContact`.
pub(super) fn makes_contact(hit: &Hit<'_>) -> bool {
    hit.usable.data.flags.contains(&MoveFlag::Contact)
}

/// The name of a roll an ability makes for `holder` about `other`, or `None` if the
/// holder isn't on the field. Any ability that rolls about another Pokémon may use it,
/// as Healer does for the ally it may cure.
pub(super) fn roll_name(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    other: PokemonId,
    ability: Effect,
    question: Question,
) -> Option<RollId> {
    let position = battle.state.position(holder)?;
    let name = ability.name();
    let occurrence = battle.count_use(position, name);
    Some(RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: name,
            target: battle.state.position(other).map(RollTarget::Position),
            hit: None,
            stage: None,
        }),
        occurrence,
        question,
    })
}

/// The reaction of Flame Body, Static, Poison Point and Poison Touch to a hit that
/// hurts: if the move makes contact, three times in ten, it tries to give `other` a
/// status, caused by `holder` through the ability, as Showdown's `trySetStatus`. It
/// rolls even if `other` can't take the status.
///
/// # Errors
///
/// If the roll can't be made, or something that would stop the status is unported.
pub(super) fn give(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    other: PokemonId,
    hit: &Hit<'_>,
    ability: Effect,
    status: StatusId,
) -> Result<(), StepError> {
    if !makes_contact(hit) {
        return Ok(());
    }
    let Some(id) = roll_name(battle, holder, other, ability, Question::Activates) else {
        return Ok(());
    };
    if battle.dice.chance(id, 3, 10)? {
        battle.try_set_status(other, status, holder, ability)?;
    }
    Ok(())
}
