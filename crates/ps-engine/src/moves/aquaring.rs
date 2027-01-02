//! Aqua Ring: its user is surrounded by a veil of water, which heals it by a sixteenth
//! of its maximum HP at the end of each turn.
//!
//! Using it starts a condition on the user, `-start|p1a: Vaporeon|Aqua Ring`, and fails
//! if it's already there. The condition heals at the end of the turn, in step 6, by its
//! holder's recorded speed (`end_of_turn.rs`), with `[from] Aqua Ring`. The heal asks the
//! `TryHeal` event first (`try_heal.rs`), so Big Root multiplies it by 5324/4096
//! (`effects/items/bigroot.rs`) and Heal Block stops it (`conditions/healblock.rs`). It
//! lasts while its holder is on the field, and Baton Pass passes it on
//! (`moves/batonpass.rs`).
//!
//! It also holds the state struct [`AquaRing`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, MoveId, PokemonId};
use serde::{Deserialize, Serialize};

fn id() -> MoveId {
    MoveId::new("aquaring").expect("Aqua Ring is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if has(battle, user) {
            return Ok(HitOutcome::Failed);
        }
        battle.start_volatile(user, Volatile::AquaRing(AquaRing {}), None);
        // Showdown names it bare here, unlike Ingrain's `move: Ingrain`.
        battle.add_start(user, Arg::BareEffect(Effect::Move(id())));
        Ok(HitOutcome::Did)
    },
};

/// What the condition does: it lasts while its holder is on the field, and heals at the
/// end of the turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(6),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                let max = u32::from(battle.state.pokemon(holder).stats().hp);
                let cause = (HealedBy::MoveCondition(id()), holder);
                battle.heal(holder, hp_share(max, 1, 16), cause)?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Whether a Pokémon has used Aqua Ring since it came in, or had it passed on.
fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<AquaRing>()
        .is_some()
}

/// Aqua Ring's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AquaRing {}
