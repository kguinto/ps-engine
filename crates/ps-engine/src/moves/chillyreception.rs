//! Chilly Reception: its user tells a chilling joke, makes it snow, and switches out.
//!
//! Before any move is used in the turn, it marks its user with a condition that lasts
//! until the end of the turn (`priority_charge.rs`), which says nothing. When the user
//! goes to use Chilly Reception, the condition writes `-prepare` first, before anything
//! that could stop the move, as Showdown's `onBeforeMove` at priority 100. If the user
//! ends up using another move, as when Encore makes it, nothing is said.
//!
//! The move sets the snow, as Snow Warning does (`changes.rs`), then switches its user
//! out (`self_switch.rs`). It fails only if both fail: the snow is already there, and its
//! side has no one to bring in.

use super::MoveHooks;
use crate::battle::Battle;
use crate::trace::Holding;
use crate::{Arg, ConditionId, Effect, EffectName, LineKind, MoveId, PokemonId, Remaining, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let id = id();
        let snow = ConditionId::new("snowscape").expect("a weather");
        let snowed = battle.set_weather(snow, user, Effect::Move(id));
        battle.switch_out(user, id);
        Ok(snowed || battle.can_bring_in(user.side))
    },
};

fn id() -> MoveId {
    MoveId::new("chillyreception").expect("Chilly Reception is a move")
}

fn condition() -> EffectName {
    Effect::Move(id()).name()
}

/// Marks the user before any move is used, as Showdown's `priorityChargeCallback`.
pub(super) fn charge(battle: &mut Battle<'_>, user: PokemonId) {
    battle.set_condition(Holding::Pokemon(user), condition(), Remaining::Turns(1));
}

/// Writes the joke, if the user was marked and is about to use Chilly Reception.
pub(crate) fn before_move(battle: &mut Battle<'_>, user: PokemonId, chosen: MoveId) {
    let marked = battle
        .state
        .pokemon(user)
        .volatiles()
        .contains_key(&condition());
    if !marked || chosen != id() {
        return;
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(Effect::Move(id())),
        Arg::Tag(Tag::Premajor, None),
    ];
    battle.add(LineKind::Prepare, args);
}
