//! Pollen Puff: an attack on a foe, but it heals an ally instead.
//!
//! Aimed at an ally, it has no power, so it does no damage and rolls nothing for it,
//! and then heals the ally by half its maximum HP, rounded down. An ally at full HP
//! isn't healed, and nothing is said: Showdown's `onHit` returns `NOT_FAIL`. Against a
//! foe it's an ordinary attack. Aimed at an ally, it also gets past a substitute, as its
//! `onTryHit` sets `move.infiltrates` (`moves/substitute.rs`).
//!
//! Showdown also stops it at an ally if its user has Heal Block, which isn't ported.

use super::AttackHooks;
use crate::arithmetic::hp_share;
use crate::{Arg, LineKind};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    powerless: Some(|_, user, target| user.side == target.side),
    hit: Some(|battle, user, target| {
        if user.side != target.side {
            return Ok(());
        }
        let pokemon = battle.state.pokemon(target);
        let (hp, max) = (pokemon.hp(), pokemon.stats().hp);
        if hp == 0 || hp >= max {
            return Ok(());
        }
        // Showdown heals at least 1.
        let amount = hp_share(max, 1, 2);
        let healed = (u32::from(hp) + amount).min(u32::from(max));
        battle.set_hp(
            target,
            u16::try_from(healed).expect("it's at most the maximum"),
        );
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Hp(battle.hp_info(target)),
        ];
        battle.add_with_hp(target, LineKind::Heal, args);
        Ok(())
    }),
    ..AttackHooks::NONE
};
