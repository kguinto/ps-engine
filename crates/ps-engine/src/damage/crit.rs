//! Whether a hit is a critical hit: the roll in Showdown's `getDamage`, then its
//! `CriticalHit` event.
//!
//! The move's stage, 1 unless its data says otherwise, is changed by its user's effects,
//! such as Scope Lens, and goes up to 4. Showdown rolls 1 in 24 at the first stage, 1 in
//! 8 at the second and 1 in 2 at the third. The fourth always crits, but still takes a
//! roll, at 1 in 1. A move that always crits doesn't roll.
//!
//! A critical hit is then put to the target's effects, which can make it an ordinary hit,
//! as Disguise does: Showdown's `CriticalHit` event, run by the event runner
//! (`event_runner.rs`). Showdown only asks it once the hit would be critical. It asks the
//! target's own handlers (`onCriticalHit`); its allies', foes' and everyone's would be
//! asked too, but no effect in Champions has one. The target's handlers can't tie with
//! each other, as only one Pokémon's effects are asked and no two of its ported
//! effects with one have the same sub-order, so the harness has no name for a tie there
//! and the engine rolls none ([`Battle::run_untied_event`]).

use std::ops::ControlFlow;

use super::Hit;
use super::steps::{Step, Steps};
use crate::battle::Battle;
use crate::conditions::DragonCheer;
use crate::event_runner;
use crate::moves::focusenergy;
use crate::{Effect, Handler, MoveId, PokemonId, Question, StepError, effects};

/// How an effect answers a critical hit on its holder, and its priority: higher goes
/// first.
#[derive(Clone, Copy)]
pub(crate) struct CriticalHit {
    /// Showdown's `onCriticalHitPriority`.
    pub priority: i8,
    /// Whether the hit stays critical, given the holder and the hit: `false` makes it an
    /// ordinary hit, as Showdown's handler does by returning `false`.
    pub run: fn(&Battle<'_>, PokemonId, &Hit<'_>) -> bool,
}

/// Whether the hit is a critical hit, after the roll and the target's effects.
pub(super) fn crit(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    steps: &mut Steps,
) -> Result<bool, StepError> {
    if !rolled(battle, hit, steps)? {
        return Ok(false);
    }
    let found = event_runner::on_pokemon(battle, hit.target, Handler::CriticalHit, |hooks| {
        hooks.critical_hit.map(|hook| (hook.priority, hook.run))
    });
    let mut crit = true;
    battle.run_untied_event(found, |battle, handler| {
        if (handler.hook)(battle, hit.target, hit) {
            return Ok(ControlFlow::Continue(()));
        }
        crit = false;
        Ok(ControlFlow::Break(()))
    })?;
    Ok(crit)
}

/// Whether the roll, or the move's data, makes the hit critical, before the target's
/// effects are asked.
fn rolled(battle: &mut Battle<'_>, hit: &Hit<'_>, steps: &mut Steps) -> Result<bool, StepError> {
    let base = hit.usable.data.crit_ratio.unwrap_or(1);
    let mut ratio = base;
    let mut effects = Vec::new();
    for (effect, hooks) in effects::of(battle, hit.user) {
        if let Some(modify) = hooks.modify_crit_ratio {
            let next = modify(battle, hit.user, hit, ratio);
            if next != ratio {
                effects.push(effect);
            }
            ratio = next;
        }
    }
    // Dragon Cheer's condition adds its own: 2 for a Dragon type when it started, else 1.
    if let Some(cheer) = battle
        .state
        .pokemon(hit.user)
        .volatiles()
        .get::<DragonCheer>()
    {
        ratio += if cheer.dragon { 2 } else { 1 };
        effects.push(Effect::Move(MoveId::new("dragoncheer").expect("a move")));
    }
    // Focus Energy's condition adds 2 (`moves/focusenergy.rs`).
    if focusenergy::has(battle, hit.user) {
        ratio += focusenergy::STAGES;
        effects.push(Effect::Move(MoveId::new(focusenergy::ID).expect("a move")));
    }
    let stage = ratio.min(4);
    steps.push(Step::new("crit-stage", Some(u32::from(base)), u32::from(stage)).with(effects));
    if let Some(will) = hit.usable.data.will_crit {
        return Ok(will);
    }
    let odds = [0, 24, 8, 2, 1][usize::from(stage)];
    if odds == 0 {
        return Ok(false);
    }
    let name = hit.roll(battle, Question::Crit);
    battle.dice.chance(name, 1, odds)
}
