//! Power Split, Guard Split and Speed Swap: the user and its target share or swap the
//! stats they have in battle (Showdown's `storedStats`, `pokemon/forme.rs`).
//!
//! Power Split gives both the average of their Attack stats, rounded down, and then of
//! their Special Attack stats; Guard Split does the same for Defense and Special
//! Defense. Speed Swap swaps their Speed stats. Stat stages aren't touched, and nothing
//! can stop the change once the move hits. Each says
//! `-activate|p1a: Alakazam|move: Power Split|[of] p2a: Snorlax`.
//!
//! The new stats are read by everything that reads a stat, as Showdown's are: damage,
//! Speed and the order of actions from the next time it's worked out, and moves such as
//! Gyro Ball. They last until the Pokémon's stats are worked out again: as it changes
//! forme, as by Mega Evolving, or leaves the field.

use super::MoveHooks;
use crate::battle::Battle;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StatsTable};

/// Power Split.
pub(super) const POWER_SPLIT: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        change(battle, user, target, "powersplit", |ours, theirs| {
            let atk = average(ours.atk, theirs.atk);
            let spa = average(ours.spa, theirs.spa);
            let split = |stats: StatsTable| StatsTable { atk, spa, ..stats };
            (split(ours), split(theirs))
        });
        Ok(HitOutcome::Did)
    },
};

/// Guard Split.
pub(super) const GUARD_SPLIT: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        change(battle, user, target, "guardsplit", |ours, theirs| {
            let def = average(ours.def, theirs.def);
            let spd = average(ours.spd, theirs.spd);
            let split = |stats: StatsTable| StatsTable { def, spd, ..stats };
            (split(ours), split(theirs))
        });
        Ok(HitOutcome::Did)
    },
};

/// Speed Swap.
pub(super) const SPEED_SWAP: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        change(battle, user, target, "speedswap", |ours, theirs| {
            (
                StatsTable {
                    spe: theirs.spe,
                    ..ours
                },
                StatsTable {
                    spe: ours.spe,
                    ..theirs
                },
            )
        });
        Ok(HitOutcome::Did)
    },
};

/// Two stats' average, rounded down, as Showdown's `Math.floor((a + b) / 2)`.
const fn average(a: u16, b: u16) -> u16 {
    u16::midpoint(a, b)
}

/// Gives the user and the target the stats `new` works out from theirs, then says so.
fn change(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
    id: &str,
    new: fn(StatsTable, StatsTable) -> (StatsTable, StatsTable),
) {
    let ours = *battle.state.pokemon(user).stats();
    let theirs = *battle.state.pokemon(target).stats();
    let (ours, theirs) = new(ours, theirs);
    // Showdown sets the target's first, but nothing reads them in between.
    battle.write_stored_stats(target, theirs);
    battle.write_stored_stats(user, ours);
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(MoveId::new(id).expect("a move"))),
        Arg::of(battle.pokemon_arg(target)),
    ];
    battle.add(LineKind::Activate, args);
}
