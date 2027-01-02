//! Guard Swap and Power Swap: the user and its target swap two of their stat stages.
//!
//! Guard Swap swaps Defense and Special Defense, and Power Swap swaps Attack and Special
//! Attack. The `onHit` of each sets the stages with no line for each and no event, so
//! nothing can stop it, and says
//! `-swapboost|p1a: Alakazam|p2a: Snorlax|def, spd|[from] move: Guard Swap`.

use super::MoveHooks;
use crate::battle::Battle;
use crate::moves::HitOutcome;
use crate::{Arg, BoostStat, Effect, LineKind, MoveId, PokemonId};

/// Guard Swap.
pub(super) const GUARD_SWAP: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        swap(
            battle,
            user,
            target,
            [BoostStat::Def, BoostStat::Spd],
            "guardswap",
        );
        Ok(HitOutcome::Did)
    },
};

/// Power Swap.
pub(super) const POWER_SWAP: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        swap(
            battle,
            user,
            target,
            [BoostStat::Atk, BoostStat::Spa],
            "powerswap",
        );
        Ok(HitOutcome::Did)
    },
};

fn swap(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
    stats: [BoostStat; 2],
    id: &str,
) {
    let (ours, theirs) = (
        *battle.state.pokemon(user).boosts(),
        *battle.state.pokemon(target).boosts(),
    );
    for stat in stats {
        battle.set_boost(user, stat, theirs.get(stat));
        battle.set_boost(target, stat, ours.get(stat));
    }
    let names = if stats[0] == BoostStat::Def {
        "def, spd"
    } else {
        "atk, spa"
    };
    let args = vec![
        battle.pokemon_arg(user),
        battle.pokemon_arg(target),
        Arg::Text(names.into()),
        Arg::from_effect(Effect::Move(MoveId::new(id).expect("a move"))),
    ];
    battle.add(LineKind::SwapBoost, args);
}
