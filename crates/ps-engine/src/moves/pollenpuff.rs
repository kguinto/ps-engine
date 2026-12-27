//! Pollen Puff: an attack on a foe, but it heals an ally instead.
//!
//! Aimed at an ally, it has no power, so it does no damage and rolls nothing for it,
//! and then heals the ally by half its maximum HP, rounded down. An ally at full HP
//! isn't healed, and nothing is said: Showdown's `onHit` returns `NOT_FAIL`. Against a
//! foe it's an ordinary attack. Aimed at an ally, it also gets past a substitute, as its
//! `onTryHit` sets `move.infiltrates` (`moves/substitute.rs`).
//!
//! Heal Block stops it at an ally (`conditions/healblock.rs`): on its user, once its
//! `move` line is written, as its `onTryMove`, which fails the move; on the ally, as it
//! would heal, as Heal Block's `onTryHeal`. Either way the move line gets `[still]`, and
//! the user says `cant|p1a: Vileplume|move: Heal Block|Pollen Puff`. The heal is
//! Showdown's `heal`, so every `TryHeal` handler is asked (`try_heal.rs`), though only
//! Heal Block's acts on it: Big Root, Liquid Ooze and Ripen act on other heals.

use super::AttackHooks;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::conditions::healblock;
use crate::{Arg, Effect, LineKind, MoveId, MoveResult, PokemonId, StepError, Tag};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    powerless: Some(|_, user, target| user.side == target.side),
    try_move: Some(|battle, user, _, _, target| {
        if target.is_none_or(|target| target.side != user.side) || !healblock::has(battle, user) {
            return Ok(None);
        }
        blocked_line(battle, user)?;
        Ok(Some(MoveResult::Failed))
    }),
    hit: Some(|battle, user, target| {
        if user.side != target.side {
            return Ok(());
        }
        let pokemon = battle.state.pokemon(target);
        let max = pokemon.stats().hp;
        // Heal Block's `onTryHeal` says so only for an ally that could be healed.
        let blocked = healblock::has(battle, target) && pokemon.hp() != max;
        // Showdown heals at least 1, and its line names no cause, as for any move.
        let id = MoveId::new("pollenpuff").expect("Pollen Puff is a move");
        let healed = battle.heal(target, hp_share(max, 1, 2), (Effect::Move(id), user))?;
        if healed == 0 && blocked {
            return blocked_line(battle, user);
        }
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Heal Block stops the move: `[still]` on its `move` line, and the user says so.
fn blocked_line(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    battle.attr_last_move(Tag::Still, None)?;
    let id = MoveId::new("pollenpuff").expect("Pollen Puff is a move");
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(healblock::effect()),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    Ok(())
}
