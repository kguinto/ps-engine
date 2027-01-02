//! Leech Seed: seeds its target, which then loses HP at the end of each turn to whoever
//! is in the seeder's position.
//!
//! A Grass type is immune, `-immune|p2a: Venusaur`, by its own `onTryImmunity`, before
//! its accuracy is rolled (`hit_immunity.rs`). It fails on a Pokémon that's seeded
//! already. Otherwise it starts a condition on its target, `-start|p2a: Snorlax|move:
//! Leech Seed`, which notes the position its user was in.
//!
//! In step 8 of the end of each turn (`end_of_turn.rs`), if the Pokémon now in that
//! position hasn't fainted, the condition takes an eighth of its holder's maximum HP, at
//! least 1, `-damage|p2a: Snorlax|206/235|[from] Leech Seed|[of] p1a: Venusaur`, and if
//! that took any, heals the Pokémon in the position by as much, as Showdown's `heal` for
//! `leechseed`: `-heal|p1a: Venusaur|120/155|[silent]`. Before the heal its effects are
//! asked (`try_heal.rs`), even at full HP: Big Root heals more, and the seeded Pokémon's
//! Liquid Ooze hurts the seeder instead. It lasts while its holder is on the field, and
//! Baton Pass passes it on, still draining to the same position.
//!
//! It also holds the state struct [`LeechSeed`], which the matching variant of
//! [`Volatile`] wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Position, StepError, Tag, TypeName};
use serde::{Deserialize, Serialize};

/// Its id, which its condition shares.
const ID: &str = "leechseed";

fn id() -> MoveId {
    MoveId::new(ID).expect("Leech Seed is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) = battle.volatile_refused(target, ID, user, Effect::Move(id()))? {
            return Ok(refusal.into());
        }
        let source_slot = battle
            .state
            .position(user)
            .expect("a move's user is on the field as it hits");
        battle.start_volatile(target, Volatile::LeechSeed(LeechSeed { source_slot }), None);
        battle.add_start(target, Arg::Effect(Effect::Move(id())));
        Ok(HitOutcome::Did)
    },
};

/// Its own check that it can affect its target: Showdown's `onTryImmunity`, which a
/// Grass type fails.
pub(crate) const EVENTS: Hooks = Hooks {
    try_immunity: Some(|battle, target, _| {
        Ok(!battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Grass))
    }),
    ..Hooks::NONE
};

/// What the condition does: it drains its holder at the end of each turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(8),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                drain(battle, holder)?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Showdown's `onResidual` for the condition.
fn drain(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(&state) = battle.state.pokemon(holder).volatiles().get::<LeechSeed>() else {
        return Ok(());
    };
    let Some(seeder) = battle.state.at(state.source_slot) else {
        return Ok(());
    };
    if battle.state.pokemon(seeder).hp() == 0 {
        return Ok(());
    }
    let max = u32::from(battle.state.pokemon(holder).stats().hp);
    let taken = battle.damage_by_move_condition_of(holder, hp_share(max, 1, 8), id(), seeder)?;
    if taken == 0 {
        return Ok(());
    }
    let healed = battle.heal_quietly(seeder, taken, (HealedBy::MoveCondition(id()), holder))?;
    if healed > 0 {
        let args = vec![
            battle.pokemon_arg(seeder),
            Arg::Hp(battle.hp_info(seeder)),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add_with_hp(seeder, LineKind::Heal, args);
    }
    Ok(())
}

/// Leech Seed's state, which Showdown keeps on its `effectState`: the position its user
/// was in (`sourceSlot`), whose Pokémon it heals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LeechSeed {
    /// The position the seeder was in as it seeded.
    pub source_slot: Position,
}
