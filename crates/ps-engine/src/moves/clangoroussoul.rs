//! Clangorous Soul: its user gives a third of its maximum HP to raise each of its stats
//! other than accuracy and evasion by one stage.
//!
//! Its `onTry` fails loudly, `-fail|p1a: Kommo-o` and `[still]`, if its user has no more
//! than 33% of its maximum HP left, compared exactly, not rounded, or a maximum HP of
//! just 1. Its `onTryHit` makes the raises from its data, as the move's own change, and
//! takes them out of the move, so they aren't made again as the move hits
//! (`moves/usable.rs`). If none of the stats moves, each says so with a `-boost` of 0,
//! and the move stops there, saying nothing more, as Showdown's `null`, but counts as
//! failed, for Stomping Tantrum next turn (`move_result.rs`). Otherwise its `onHit`
//! takes 33% of its user's maximum HP, rounded down, with no cause, as Showdown's
//! `directDamage`, which can't knock it out, as it has more than that.

use super::{MoveHooks, OwnTryHit};
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;
use crate::{Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let pokemon = battle.state.pokemon(user);
        let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
        (hp * 100 <= max * 33 || max == 1).then_some(Refusal::Loud)
    }),
    try_hit: Some(OwnTryHit::Act(|battle, user, _| {
        let id = id();
        let changes = super::boosts(battle.patch.moves[id.as_str()]);
        let raised = battle.boost(user, &changes, Some(user), Effect::Move(id), false)?;
        Ok((!raised).then_some(Refusal::Quiet))
    })),
    hit: |battle, user, _| {
        let max = u32::from(battle.state.pokemon(user).stats().hp);
        super::substitute::direct_damage(battle, user, (max * 33 / 100).max(1));
        Ok(HitOutcome::Nothing)
    },
};

fn id() -> MoveId {
    MoveId::new("clangoroussoul").expect("Clangorous Soul is a move")
}

/// Whether a move is Clangorous Soul, whose code makes its stat changes rather than its
/// data (`moves/usable.rs`).
pub(crate) fn is(id: MoveId) -> bool {
    id == self::id()
}
