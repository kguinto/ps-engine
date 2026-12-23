//! Shed Tail: its user pays half its maximum HP, rounded up, to make a substitute, then
//! switches out, and the Pokémon that comes in gets the substitute and nothing else.
//!
//! Before anything, Showdown's `onTryHit` checks, writing its own line and stopping the
//! move without `[still]`:
//!
//! - its user's side has no one to bring in: `-fail|p1a: Sceptile`. Showdown also fails
//!   it for a Pokémon in Commander's mouth, which isn't ported;
//! - its user has a substitute already: `-fail|p1a: Sceptile|move: Shed Tail`.
//!   Substitute isn't ported, so no Pokémon can have one;
//! - its user has half its maximum HP or less, rounded up:
//!   `-fail|p1a: Sceptile|move: Shed Tail|[weak]`.
//!
//! Otherwise it makes the substitute, which needs Substitute, so the battle stops there
//! as unported. Once Substitute is ported, what's left is its HP cost (Showdown's
//! `directDamage`), marking its user to switch out with no chance for Pursuit, as Baton
//! Pass does (`self_switch.rs`), and passing on only the substitute
//! (`conditions/lifecycle.rs`, `copy_volatiles`).

use std::borrow::Cow;

use super::MoveHooks;
use crate::{Arg, Effect, LineKind, MoveId, StepError, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let mut args = vec![Arg::Pokemon(battle.pokemon_ref(user))];
        if !battle.can_bring_in(user.side) {
            battle.add(LineKind::Fail, args);
            return Ok(true);
        }
        let pokemon = battle.state.pokemon(user);
        if pokemon.hp() <= pokemon.stats().hp.div_ceil(2) {
            let id = MoveId::new("shedtail").expect("Shed Tail is a move");
            args.push(Arg::Effect(Effect::Move(id)));
            args.push(Arg::Tag(Tag::Weak, None));
            battle.add(LineKind::Fail, args);
            return Ok(true);
        }
        // The substitute it makes.
        Err(StepError::Unported(Cow::Borrowed("move: Substitute")))
    },
};
