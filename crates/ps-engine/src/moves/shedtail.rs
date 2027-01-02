//! Shed Tail: its user pays half its maximum HP, rounded up, to make a substitute, then
//! switches out, and the Pokémon that comes in gets the substitute and nothing else.
//!
//! Its own check (`onTryHit`) fails it, writing its own line with no `[still]`, as it
//! returns `NOT_FAIL`, if:
//!
//! - its user's side has no one to bring in, or it's a Dondozo with a Tatsugiri inside
//!   its mouth through Commander (`conditions/commanding.rs`): `-fail|p1a: Sceptile`;
//! - its user has a substitute already: `-fail|p1a: Sceptile|move: Shed Tail`;
//! - its user has half its maximum HP or less, rounded up:
//!   `-fail|p1a: Sceptile|move: Shed Tail|[weak]`.
//!
//! The move still counts as failed, for Stomping Tantrum next turn (`move_result.rs`).
//!
//! Otherwise it makes a substitute (`moves/substitute.rs`), saying
//! `-start|p1a: Sceptile|Substitute|[from] move: Shed Tail`, and takes half its user's
//! maximum HP, rounded up, with no cause (Showdown's `directDamage`). Then it marks its
//! user to switch out with no chance for Pursuit, as Baton Pass does
//! (`self_switch.rs`), and only the substitute is passed on
//! (`conditions/copy_volatiles.rs`).

use super::{MoveHooks, OwnTryHit, substitute};
use crate::conditions::commanding;
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, LineKind, MoveId, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Act(|battle, user, _| {
        let mut args = vec![battle.pokemon_arg(user)];
        if !battle.can_bring_in(user.side) || commanding::commander_of(battle, user).is_some() {
            battle.add(LineKind::Fail, args);
            return Ok(Some(Refusal::Quiet));
        }
        let id = id();
        if substitute::has(battle, user) {
            args.push(Arg::Effect(Effect::Move(id)));
            battle.add(LineKind::Fail, args);
            return Ok(Some(Refusal::Quiet));
        }
        let max = battle.state.pokemon(user).stats().hp;
        if battle.state.pokemon(user).hp() <= max.div_ceil(2) {
            args.push(Arg::Effect(Effect::Move(id)));
            args.push(Arg::Tag(Tag::Weak, None));
            battle.add(LineKind::Fail, args);
            return Ok(Some(Refusal::Quiet));
        }
        Ok(None)
    })),
    hit: |battle, user, _| {
        let max = battle.state.pokemon(user).stats().hp;
        substitute::start(battle, user, true);
        substitute::direct_damage(battle, user, u32::from(max.div_ceil(2)));
        battle.switch_out(user, id());
        Ok(HitOutcome::Did)
    },
};

fn id() -> MoveId {
    MoveId::new("shedtail").expect("Shed Tail is a move")
}
