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
//!
//! It also holds the state struct [`ChillyReception`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile, Weather};
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag};
use serde::{Deserialize, Serialize};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let id = id();
        let snowed = battle.set_weather(Weather::Snowscape, user, Effect::Move(id));
        battle.switch_out(user, id);
        Ok(snowed || battle.can_bring_in(user.side))
    },
};

fn id() -> MoveId {
    MoveId::new("chillyreception").expect("Chilly Reception is a move")
}

/// What the mark does beyond the joke: it lasts until the end of the turn, and ends
/// saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
    drag_out: None,
};

/// Marks the user before any move is used, as Showdown's `priorityChargeCallback`,
/// unless it's marked already.
pub(super) fn charge(battle: &mut Battle<'_>, user: PokemonId) {
    let volatiles = battle.state.pokemon(user).volatiles();
    if volatiles.get::<ChillyReception>().is_none() {
        let mark = Volatile::ChillyReception(ChillyReception {});
        battle.start_volatile(user, mark, Some(1));
    }
}

/// Writes the joke, if the user was marked and is about to use Chilly Reception.
pub(crate) fn before_move(battle: &mut Battle<'_>, user: PokemonId, chosen: MoveId) {
    let marked = battle
        .state
        .pokemon(user)
        .volatiles()
        .get::<ChillyReception>()
        .is_some();
    if !marked || chosen != id() {
        return;
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(id())),
        Arg::Tag(Tag::Premajor, None),
    ];
    battle.add(LineKind::Prepare, args);
}

/// Chilly Reception's mark's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChillyReception {}
