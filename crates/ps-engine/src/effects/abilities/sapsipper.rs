//! Sap Sipper: a Grass move aimed at its holder by someone else raises its Attack by one
//! instead, or it's immune if its Attack can't go higher.
//!
//! Showdown's `onTryHit`, at priority 1, before type immunity (`try_hit.rs`): after
//! Psychic Terrain's and Protect's, and before the other abilities' at 0, which only
//! matters for a spread move, whose targets' handlers are sorted together. Showdown also
//! gives it an `onAllyTryHitSide` (`try_hit_side.rs`), which would raise the holder's
//! Attack as an ally uses a Grass move aimed at their own side, but no move in Champions
//! is one.
//! Mold Breaker's moves ignore it (`broken_abilities.rs`).

use crate::TypeName;
use crate::effects::Hooks;
use crate::trace::Bearer;
use crate::try_hit::TryHit;
use crate::try_hit_side::AllyTryHitSide;
use crate::{AbilityId, BoostStat, Effect};

const ID: &str = "sapsipper";

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 1,
        run: |battle, _, at| super::absorb(battle, at, TypeName::Grass, ID, super::raise_attack),
    }),
    ally_try_hit_side: Some(AllyTryHitSide {
        priority: 0,
        run: |battle, holder, side_move| {
            let Bearer::Pokemon(holder) = holder else {
                return Ok(true);
            };
            if side_move.user == holder
                || side_move.side != side_move.user.side
                || side_move.usable.kind != Some(TypeName::Grass)
            {
                return Ok(true);
            }
            let ability = Effect::Ability(AbilityId::new(ID).expect("an ability"));
            let user = Some(side_move.user);
            battle.boost(holder, &[(BoostStat::Atk, 1)], user, ability, false)?;
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
