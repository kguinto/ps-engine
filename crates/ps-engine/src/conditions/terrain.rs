//! What the four terrains do at the end of the turn, and when they end.
//!
//! Each counts down in step 27 of the end of the turn, after Trick Room (its sub-order
//! is 7, Trick Room's 1), and ends when it runs out: `-fieldend`, then Showdown runs
//! `TerrainChange` on everyone on the field, which nothing ported reacts to but which is
//! a moment for rolls. What they do to moves and statuses is where those are worked out
//! (`damage.rs`, `hit_steps.rs`, `changes.rs`).
//!
//! Grassy Terrain heals everyone on the field at the end of the turn, earlier, in step 5.
//! That isn't ported, so the battle stops at the terrain's step if anyone on the field
//! with HP left could be healed by it.

use std::borrow::Cow;

use super::field::counts_down;
use super::{ConditionHooks, ConditionResidual, Terrain};
use crate::battle::Battle;
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind, Question, StepError};

/// What every terrain does.
pub(super) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        unported: Some(grassy_healing),
        ..counts_down(27, 7)
    }),
    end: Some(end),
    no_copy: false,
    drag_out: None,
};

/// The error for Grassy Terrain's healing, if anyone could be healed by it.
fn grassy_healing(battle: &Battle<'_>) -> Option<StepError> {
    if !battle.state.field.terrain_is(Terrain::GrassyTerrain) {
        return None;
    }
    let hurt = battle.state.active().iter().any(|(_, p)| {
        let pokemon = battle.state.pokemon(*p);
        // Showdown heals no one out of HP.
        pokemon.hp() > 0 && pokemon.hp() < pokemon.stats().hp
    });
    hurt.then_some(StepError::Unported(Cow::Borrowed(
        "Grassy Terrain's healing",
    )))
}

/// The terrain has run out.
fn end(battle: &mut Battle<'_>, _: Holding, effect: Effect) {
    battle.add(LineKind::FieldEnd, vec![Arg::Effect(effect)]);
    // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
    let name = battle.count_moment(Question::TerrainOrder);
    battle.trace_field_ties(name);
}
