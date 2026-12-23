//! Trick Room: for 5 turns, slower Pokémon move first.
//!
//! It's a condition on the whole field. Champions makes Speed negative under it when
//! ordering moves and effects (`speed.rs`). Using it again while it's there ends it
//! instead. It counts down in step 27 of the end of the turn, before terrain (its
//! sub-order is 1, the terrain's 7), and says so when it ends.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, PseudoWeather};
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind, Tag};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let condition = PseudoWeather::TrickRoom;
        let effect = Arg::Effect(condition.effect());
        if battle.state.field().has(condition) {
            battle.remove_condition(At::PseudoWeather(condition));
            battle.add(LineKind::FieldEnd, vec![effect]);
            return Ok(true);
        }
        battle.start_pseudo_weather(condition, Some(TURNS));
        let of = Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(user)))),
        );
        battle.add(LineKind::FieldStart, vec![effect, of]);
        Ok(true)
    },
};

/// What the condition does.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(crate::conditions::counts_down(27, 1)),
    end: Some(end),
    no_copy: false,
    drag_out: None,
};

fn end(battle: &mut Battle<'_>, _: Holding, effect: Effect) {
    battle.add(LineKind::FieldEnd, vec![Arg::Effect(effect)]);
}
