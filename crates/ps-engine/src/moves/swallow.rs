//! Swallow: its user heals by what it stored with Stockpile (`moves/stockpile.rs`), which
//! it then uses up.
//!
//! It fails, `-fail|p1a: Swalot` with `[still]`, if its user has stored nothing (its own
//! `onTry`). Otherwise its own `onHit` heals its user by a quarter of its maximum HP for
//! one layer, half for two and all of it for three, each rounded as Showdown's `modify`,
//! with a plain `-heal` line. If that heals nothing, as at full HP, it says
//! `-fail|p1a: Swalot|heal`. Either way it then uses up the layers, taking back the stat
//! changes Stockpile made, and the move doesn't fail.

use super::MoveHooks;
use super::stockpile;
use crate::arithmetic::Modifier;
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, LineKind, MoveId};

/// The share of its user's maximum HP it heals, by the layers stored.
const SHARES: [Modifier; 3] = [Modifier::QUARTER, Modifier::HALF, Modifier::ONE];

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| (stockpile::layers(battle, user) == 0).then_some(Refusal::Loud)),
    try_hit: None,
    hit: |battle, user, _| {
        let layers = stockpile::layers(battle, user).max(1);
        let share = SHARES[usize::from(layers - 1)];
        let max = u32::from(battle.state.pokemon(user).stats().hp);
        let swallow = Effect::Move(MoveId::new("swallow").expect("Swallow is a move"));
        if battle.heal(user, share.apply(max), (swallow, user))? == 0 {
            let args = vec![battle.pokemon_arg(user), Arg::Text("heal".into())];
            battle.add(LineKind::Fail, args);
        }
        stockpile::use_up(battle, user)?;
        Ok(HitOutcome::Did)
    },
};
