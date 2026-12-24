//! Shed Tail: its user pays half its maximum HP, rounded up, to make a substitute, then
//! switches out, and the Pokémon that comes in gets the substitute and nothing else.
//!
//! Before anything, Showdown's `onTryHit` checks, writing its own line and stopping the
//! move without `[still]`. The engine checks in `hit`, which comes to the same for a move
//! that targets its user:
//!
//! - its user's side has no one to bring in: `-fail|p1a: Sceptile`. Showdown also fails
//!   it for a Pokémon in Commander's mouth, which isn't ported;
//! - its user has a substitute already: `-fail|p1a: Sceptile|move: Shed Tail`;
//! - its user has half its maximum HP or less, rounded up:
//!   `-fail|p1a: Sceptile|move: Shed Tail|[weak]`.
//!
//! Otherwise it makes a substitute (`moves/substitute.rs`), saying
//! `-start|p1a: Sceptile|Substitute|[from] move: Shed Tail`, and takes half its user's
//! maximum HP, rounded up, with no cause (Showdown's `directDamage`). Then it marks its
//! user to switch out with no chance for Pursuit, as Baton Pass does
//! (`self_switch.rs`), and only the substitute is passed on
//! (`conditions/lifecycle.rs`, `copy_volatiles`).

use super::{MoveHooks, substitute};
use crate::{Arg, Effect, LineKind, MoveId, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let mut args = vec![Arg::Pokemon(battle.pokemon_ref(user))];
        if !battle.can_bring_in(user.side) {
            battle.add(LineKind::Fail, args);
            return Ok(true);
        }
        let id = MoveId::new("shedtail").expect("Shed Tail is a move");
        if substitute::has(battle, user) {
            args.push(Arg::Effect(Effect::Move(id)));
            battle.add(LineKind::Fail, args);
            return Ok(true);
        }
        let max = battle.state.pokemon(user).stats().hp;
        if battle.state.pokemon(user).hp() <= max.div_ceil(2) {
            args.push(Arg::Effect(Effect::Move(id)));
            args.push(Arg::Tag(Tag::Weak, None));
            battle.add(LineKind::Fail, args);
            return Ok(true);
        }
        substitute::start(battle, user, true);
        substitute::direct_damage(battle, user, u32::from(max.div_ceil(2)));
        battle.switch_out(user, id);
        Ok(true)
    },
};
