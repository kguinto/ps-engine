//! Spit Up: an attack whose power comes from what its user stored with Stockpile
//! (`moves/stockpile.rs`), which it then uses up.
//!
//! It fails, `-fail|p1a: Swalot` with `[still]`, if its user has stored nothing (its own
//! `onTry`). Its power is 100 for each layer stored, as its `basePowerCallback` works it
//! out. Once it has been used, whether it hit or not, its own `onAfterMove` uses up the
//! stored layers, taking back the stat changes Stockpile made (`after_move.rs`).

use super::AttackHooks;
use super::stockpile;
use crate::after_move::AfterMove;
use crate::effects::Hooks;
use crate::status_guards::Refusal;

/// Its power for each layer stored.
const POWER_PER_LAYER: u32 = 100;

/// What it does as it's used and as it works out its power.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| (stockpile::layers(battle, user) == 0).then_some(Refusal::Loud)),
    power: Some(|battle, hit| Ok(u32::from(stockpile::layers(battle, hit.user)) * POWER_PER_LAYER)),
    ..AttackHooks::NONE
};

/// Its own handler in the `AfterMove` event.
pub(crate) const EVENTS: Hooks = Hooks {
    after_move: Some(AfterMove {
        priority: 0,
        run: |battle, user, _| stockpile::use_up(battle, user),
    }),
    ..Hooks::NONE
};
