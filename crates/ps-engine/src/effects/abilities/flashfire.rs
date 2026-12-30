//! Flash Fire: a Fire move aimed at its holder by someone else does nothing to it, and
//! starts a boost of half again to its holder's Fire moves.
//!
//! Taking the move is Showdown's `onTryHit`, before type immunity (`try_hit.rs`): the
//! first time, it starts the `flashfire` condition on its holder, saying
//! `-start|…|ability: Flash Fire`; once that's there, the holder is immune instead,
//! `-immune|…|[from] ability: Flash Fire`. Showdown's handler also makes the move
//! unable to miss before it does, so once it takes a move aimed at more than one
//! Pokémon, none of the move's other targets rolls for accuracy ([`took`]).
//!
//! The condition raises its holder's Attack or Special Attack for a Fire move by half,
//! at priority 5 (`damage/stats.rs`). From patch 2026.12.2, Champions' own version
//! doesn't check that its holder still has Flash Fire, and losing the ability doesn't
//! end it: it lasts while its holder is on the field, goes, saying nothing, when it
//! leaves, and isn't passed on by Baton Pass (Showdown's `noCopy`). The Showdown each
//! earlier patch is checked against has only the base game's: the boost needs its holder
//! to have the ability working, as Showdown's `hasAbility`, and the ability's `onEnd`
//! (`ability_end.rs`) ends the condition, saying `-end|…|ability: Flash Fire|[silent]`,
//! whenever the ability ends, as its holder switches out too, but not as it faints, since
//! Showdown's `removeVolatile` does nothing to a Pokémon with no HP. Mold Breaker would
//! ignore the ability, but isn't ported.
//!
//! It also holds the state struct [`FlashFire`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{Hooks, ModifyStat};
use crate::moves::Usable;
use crate::try_hit::TryHit;
use crate::{AbilityId, Arg, Effect, LineKind, PatchId, PokemonId, Tag, TypeName};
use serde::{Deserialize, Serialize};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            super::absorb(
                battle,
                at,
                TypeName::Fire,
                "flashfire",
                |battle, holder, _, ability| {
                    let boosted = battle
                        .state
                        .pokemon(holder)
                        .volatiles()
                        .get::<FlashFire>()
                        .is_some();
                    if boosted {
                        return Ok(false);
                    }
                    battle.start_volatile(holder, Volatile::FlashFire(FlashFire {}), None);
                    battle.add_start(holder, Arg::Effect(ability));
                    Ok(true)
                },
            )
        },
    }),
    end: Some(|battle, holder, _| {
        // Its `onEnd` ends the condition with `removeVolatile`, which leaves it on a
        // holder that is fainting.
        if battle.state.patch() >= CHAMPIONS_FROM
            || battle.state.pokemon(holder).hp() == 0
            || battle
                .state
                .pokemon(holder)
                .volatiles()
                .get::<FlashFire>()
                .is_none()
        {
            return Ok(());
        }
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Effect(flash_fire()),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileEnd, args);
        battle.remove_condition(At::Volatile(holder, "flashfire"));
        Ok(())
    }),
    ..Hooks::NONE
};

/// The first patch with Champions' own Flash Fire.
const CHAMPIONS_FROM: PatchId = PatchId {
    year: 2026,
    month: 12,
    day: 2,
};

fn flash_fire() -> Effect {
    Effect::Ability(AbilityId::new("flashfire").expect("an ability"))
}

/// What the condition does beyond the boost: it lasts until its holder leaves, and
/// Baton Pass leaves it behind.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// What the condition does to its holder's Fire attacks: half again to the attacking
/// stat, at priority 5.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_atk: Some(BOOST),
    modify_spa: Some(BOOST),
    ..Hooks::NONE
};

const BOOST: ModifyStat = ModifyStat {
    priority: 5,
    run: |battle, holder, hit| {
        let works =
            battle.state.patch() >= CHAMPIONS_FROM || battle.ability_works(holder, "flashfire");
        Ok((works && hit.kind() == Some(TypeName::Fire)).then_some(Modifier::ONE_AND_A_HALF))
    },
};

/// Whether a target's Flash Fire took a move it stopped, which makes the move unable to
/// miss its other targets, as Showdown's `move.accuracy = true` in its `onTryHit`.
pub(crate) fn took(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    target != user && usable.kind == Some(TypeName::Fire) && battle.has_ability(target, "flashfire")
}

/// Flash Fire's boost's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FlashFire {}
