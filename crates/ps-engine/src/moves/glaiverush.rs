//! Glaive Rush: an attack that leaves its user open until it moves again.
//!
//! Once a hit is done, its `self` effect starts a condition on its user (`glaiverush`),
//! with the user's other changes (`side_effects.rs`), so a miss, or a target that a
//! protection kept it from, starts none. It says `-singlemove|p1a: Baxcalibur|Glaive
//! Rush|[silent]` as it starts, and does nothing if the user has it already. Baton Pass
//! leaves it behind (`noCopy`).
//!
//! While it's there, every move aimed at its holder:
//!
//! - can't miss it: the condition's `onAccuracy` (`accuracy.rs`), even a one-hit knockout
//!   move's;
//! - does twice the damage to it, as a final modifier: its `onSourceModifyDamage`
//!   (`damage/final_modifiers.rs`).
//!
//! It ends, without a word, as its holder goes to use its next move, before anything can
//! stop the move: its `onBeforeMove`, at priority 100 (`move_checks.rs`). Otherwise it
//! lasts while its holder is on the field.
//!
//! It also holds the state struct [`GlaiveRush`], which the matching variant of
//! [`Volatile`] wraps.

use serde::{Deserialize, Serialize};

use super::AttackHooks;
use crate::accuracy::AccuracyCheck;
use crate::arithmetic::Modifier;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{Hooks, ModifyDamage};
use crate::move_checks::BeforeMove;
use crate::{Arg, Effect, LineKind, MoveId, Tag, Visibility};

/// Its id, which its condition shares.
const ID: &str = "glaiverush";

pub(super) const HOOKS: AttackHooks = AttackHooks {
    self_hit: Some(|battle, user| {
        let pokemon = battle.state.pokemon(user);
        if pokemon.hp() == 0 || pokemon.volatiles().get::<GlaiveRush>().is_some() {
            return Ok(());
        }
        let effect = Effect::Move(MoveId::new(ID).expect("Glaive Rush is a move"));
        if battle.volatile_refused(user, ID, user, effect)?.is_some() {
            return Ok(());
        }
        battle.start_volatile(user, Volatile::GlaiveRush(GlaiveRush {}), None);
        let args = vec![
            battle.pokemon_arg(user),
            Arg::BareEffect(effect),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::SingleMove, args);
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// What the condition does beyond the moments the event runner runs: it lasts while its
/// holder is on the field, and Baton Pass leaves it behind.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: every move aimed at its
/// holder can't miss and does twice the damage, until the holder goes to move.
pub(crate) const EVENTS: Hooks = Hooks {
    accuracy: Some(AccuracyCheck {
        priority: 0,
        run: |_, _, _, _, _| Ok(true),
    }),
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, _, _| Ok(Some(Modifier::DOUBLE)),
    }),
    before_move: Some(BeforeMove {
        priority: 100,
        run: |battle, _, user, _| {
            battle.end_condition(At::Volatile(user, ID));
            Ok(true)
        },
    }),
    ..Hooks::NONE
};

/// Glaive Rush's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GlaiveRush {}
