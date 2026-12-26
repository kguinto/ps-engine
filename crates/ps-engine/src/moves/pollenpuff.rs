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
//! the user says `cant|p1a: Vileplume|move: Heal Block|Pollen Puff`.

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
        blocked(battle, user)?;
        Ok(Some(MoveResult::Failed))
    }),
    hit: Some(|battle, user, target| {
        if user.side != target.side {
            return Ok(());
        }
        let pokemon = battle.state.pokemon(target);
        let (hp, max) = (pokemon.hp(), pokemon.stats().hp);
        if hp == 0 || hp >= max {
            return Ok(());
        }
        if healblock::has(battle, target) {
            return blocked(battle, user);
        }
        // Showdown heals at least 1.
        let amount = hp_share(max, 1, 2);
        let healed = (u32::from(hp) + amount).min(u32::from(max));
        battle.set_hp(
            target,
            u16::try_from(healed).expect("it's at most the maximum"),
        );
        let args = vec![battle.pokemon_arg(target), Arg::Hp(battle.hp_info(target))];
        battle.add_with_hp(target, LineKind::Heal, args);
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Heal Block stops the move: `[still]` on its `move` line, and the user says so.
fn blocked(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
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
