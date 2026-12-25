//! Flying Press: a Fighting move that's also as effective as a Flying move would be.
//!
//! Its own `onEffectiveness` adds a Flying move's effectiveness against each of the
//! target's types to its own (`damage/effectiveness.rs`). A type immune to Flying adds
//! nothing, as Showdown's `getEffectiveness` counts immunity as neutral, and only its
//! Fighting type decides whether the target is immune (`hit_immunity.rs`), so a Ghost
//! type is.

use crate::TypeName;
use crate::damage::Effectiveness;
use crate::effects::Hooks;
use crate::type_chart;

/// Its own handler in the `Effectiveness` event.
pub(crate) const EVENTS: Hooks = Hooks {
    effectiveness: Some(Effectiveness {
        priority: 0,
        run: |battle, _, defending, _, steps| {
            Some(steps + type_chart::effectiveness(battle.patch, TypeName::Flying, &[defending]))
        },
    }),
    ..Hooks::NONE
};
