//! The `AfterBoost` event: what reacts once a Pokémon's stats have changed, or been asked
//! to, as Showdown's `boost` asks last, whatever the change did (`stat_changes.rs`).
//!
//! The event runner (`event_runner.rs`) collects the handlers of the Pokémon whose stats
//! changed (`onAfterBoost`), as Rattled raises its holder's Speed after Intimidate and
//! Adrenaline Orb is used, and those of its foes on the field with HP left
//! (`onFoeAfterBoost`), as Mirror Herb and Opportunist note a foe's raise to copy later
//! (`copied_boosts.rs`). Each is called with its holder and the change, capped and as
//! the target's effects left it. No side or field condition in Champions has an
//! `onAfterBoost`, and no effect has an `onAllyAfterBoost` or `onAnyAfterBoost`.
//!
//! Handlers at the same priority are put in order by the recorded speed of their
//! holders, then ability before item, so a foe's Mirror Herb can tie with the target's
//! Adrenaline Orb, or with another foe's Mirror Herb. A tie is settled by the roll named
//! after the Pokémon whose stats changed and what caused the change, counted each time
//! this is asked: `t3:p2a:dragondance:after-boost:effect-order`. The harness names
//! Showdown's shuffle the same way (`names.ts`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{AfterBoost, Hooks};
use crate::event_runner;
use crate::roll_name::Stage;
use crate::stat_changes::Attempt;
use crate::{EffectMoment, Handler, Moment, Question, StepError};

/// Runs the `AfterBoost` event once `attempt` has changed its target's stats, or tried
/// to. The target is on the field.
///
/// # Errors
///
/// If a handler returns one, or a tie's roll can't be made.
pub(crate) fn run(battle: &mut Battle<'_>, attempt: &Attempt) -> Result<(), StepError> {
    let target = attempt.target;
    let Some(position) = battle.state.position(target) else {
        return Ok(());
    };
    let pick = |which: fn(&Hooks) -> Option<AfterBoost>| {
        move |hooks: &Hooks| which(hooks).map(|hook| (0, hook))
    };
    let holders = battle.event_holders(target, attempt.source);
    let mut found = Vec::new();
    if holders.own {
        found = event_runner::on_pokemon(
            battle,
            target,
            Handler::AfterBoost,
            pick(|hooks| hooks.after_boost),
        );
    }
    for &foe in &holders.foes {
        found.extend(event_runner::on_pokemon(
            battle,
            foe,
            Handler::FoeAfterBoost,
            pick(|hooks| hooks.foe_after_boost),
        ));
    }
    let moment = Moment::Effect(EffectMoment {
        user: position,
        effect: attempt.effect.name(),
        target: None,
        hit: None,
        stage: Some(Stage::AfterBoost),
    });
    let name = battle.count_at(moment, Question::EffectOrder);
    battle.run_event(name, found, |battle, handler| {
        let holder = handler.pokemon().unwrap_or(target);
        (handler.hook)(battle, holder, attempt)?;
        Ok(ControlFlow::Continue(()))
    })
}
