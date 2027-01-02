//! Charge: raises its user's Special Defense, and doubles the power of its next Electric
//! move.
//!
//! The stat change is in its data. Then it starts a condition on its user, saying
//! `-start|p1a: Jolteon|Charge`, and says it again if it's used while the condition is
//! there, as Showdown's `onRestart`, which changes nothing else. The condition doubles
//! its holder's Electric moves at priority 9 in the `BasePower` event
//! (`damage/base_power.rs`). It ends, saying `-end|p1a: Jolteon|Charge|[silent]`, once
//! its holder has used an Electric move other than Charge (Showdown's `onAfterMove`,
//! its hook table's entry for the `AfterMove` event, `after_move.rs`), or had one stopped
//! before it was used (`onMoveAborted`, its entry for the `MoveAborted` event,
//! `move_aborted.rs`). Otherwise it lasts while its
//! holder is on the field.
//!
//! Electromorphosis starts it too, as its holder is hurt by an attack
//! ([`start_from_ability`]), naming the attack and the ability:
//! `-start|p1a: Bellibolt|Charge|Dragon Claw|[from] ability: Electromorphosis`. Wind
//! Power would too, but isn't ported.
//!
//! It also holds the state struct [`Charge`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::after_move::AfterMove;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::{BasePower, Hooks};
use crate::move_aborted::MoveAborted;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError, Tag, TypeName};
use serde::{Deserialize, Serialize};

/// What the condition does beyond doubling power: it lasts until it's used up.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does to its holder's Electric attacks.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 9,
        run: |_, _, hit, _| Ok((hit.kind() == Some(TypeName::Electric)).then_some(Modifier::DOUBLE)),
    }),
    // Once its holder has used an Electric move other than Charge, as that move was
    // used: Struggle, which Showdown makes typeless, doesn't count.
    after_move: Some(AfterMove {
        priority: 0,
        run: |battle, user, usable| {
            if usable.kind == Some(TypeName::Electric) && usable.id != id() {
                end(battle, user);
            }
            Ok(())
        },
    }),
    // Once an Electric move of its holder's other than Charge is stopped before it was
    // used. It can tie with a two-turn move's charge (`two_turn.rs`).
    move_aborted: Some(MoveAborted {
        priority: 0,
        run: |battle, _, user, id| {
            if uses_up(battle, id) {
                end(battle, user);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// The move, whose condition is named after it.
pub(crate) fn id() -> MoveId {
    MoveId::new("charge").expect("Charge is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let restart = battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<Charge>()
            .is_some();
        if !restart {
            battle.start_volatile(user, Volatile::Charge(Charge {}), None);
        }
        battle.add_start(user, Arg::BareEffect(effect()));
        // Showdown's `addVolatile` gives `true` for a new condition, but what the
        // condition's `onRestart` gives, nothing, for one it has already.
        Ok(if restart {
            HitOutcome::Nothing
        } else {
            HitOutcome::Did
        })
    },
};

/// Starts the condition on `holder` from an ability, as Showdown's `addVolatile`: not on
/// a holder with no HP left, and as `onRestart` if it's there already, which only says
/// so again. Otherwise effects may refuse it first (`TryAddVolatile`, `status_guards.rs`).
/// Either way the line names the move `by` that set it off, used by `source`, and the
/// ability.
///
/// # Errors
///
/// If an effect that may refuse it returns one, or a roll for their order can't be made.
pub(crate) fn start_from_ability(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    ability: Effect,
    source: PokemonId,
    by: MoveId,
) -> Result<(), StepError> {
    if battle.state.pokemon(holder).hp() == 0 {
        return Ok(());
    }
    let there = battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<Charge>()
        .is_some();
    if !there {
        if battle
            .volatile_refused(holder, "charge", source, ability)?
            .is_some()
        {
            return Ok(());
        }
        battle.start_volatile(holder, Volatile::Charge(Charge {}), None);
    }
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::BareEffect(effect()),
        Arg::BareEffect(Effect::Move(by)),
        Arg::from_effect(ability),
    ];
    battle.add(LineKind::VolatileStart, args);
    Ok(())
}

/// Whether a move uses up Charge: an Electric move other than Charge itself.
fn uses_up(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()].r#type == TypeName::Electric && id.as_str() != "charge"
}

/// Ends the condition, if it's there and its holder has HP left, as Showdown's
/// `removeVolatile`: a holder knocked out by its own move, as by Supercell Slam's crash,
/// keeps it, with nothing said, until it faints.
fn end(battle: &mut Battle<'_>, holder: PokemonId) {
    if !battle.remove_volatile(holder, "charge") {
        return;
    }
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::BareEffect(effect()),
        Arg::Tag(Tag::Silent, None),
    ];
    battle.add(LineKind::VolatileEnd, args);
}

/// Charge's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Charge {}
