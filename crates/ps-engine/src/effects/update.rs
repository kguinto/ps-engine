//! Showdown's `Update`: the check for effects waiting to act, such as a berry its holder
//! can now eat, made on everyone on the field after each action and at set points in a
//! turn. Unlike most moments it isn't run by the event runner, since Showdown runs it
//! with `eachEvent`, as `run_on_field` explains.

use super::{Hook, Hooks, of, still_has, sub_order};
use crate::battle::Battle;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Handler, Question, RollId, StepError};

/// Runs the effects waiting to act: Showdown's `Update`, which it runs on everyone on the
/// field after each action. They go by priority, then recorded speed, an ability before
/// an item, with ties settled by the roll `name`.
pub(crate) fn update(battle: &mut Battle<'_>, name: RollId) -> Result<(), StepError> {
    run_on_field(battle, name, Handler::Update, |hooks| hooks.update)
}

impl Battle<'_> {
    /// Showdown's check for effects waiting to act (`Update`), made after each action
    /// and at set points in a turn: a moment, counted whether or not anything acts, then
    /// the effects that act at it.
    pub(crate) fn check_waiting(&mut self) -> Result<(), StepError> {
        let name = self.count_moment(Question::EffectOrder);
        update(self, name)
    }
}

/// Runs one hook of everyone on the field, by priority, then recorded speed, then
/// sub-order, with ties settled by the roll `name`.
///
/// This is Showdown's `eachEvent`, not one `runEvent`: it sorts the Pokémon on the field
/// by recorded speed with `speedSort`, which the harness names as a sort of Pokémon, and
/// then runs the event on each in turn. So it's sorted here as Pokémon are, rather than
/// by the event runner. Each Pokémon's own handlers are its ability's and item's, which
/// never tie with each other, and every ported hook has priority 0, so sorting them all
/// together comes to the same order.
fn run_on_field(
    battle: &mut Battle<'_>,
    name: RollId,
    handler: Handler,
    which: fn(&Hooks) -> Option<Hook>,
) -> Result<(), StepError> {
    let mut waiting = Vec::new();
    for (position, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        for (effect, hooks) in of(battle, holder) {
            if let Some(hook) = which(&hooks) {
                let speed = battle.state.pokemon(holder).recorded_speed();
                let precedence = Precedence::speed(speed)
                    .priority(hook.priority)
                    .sub_order(sub_order(effect));
                waiting.push((precedence, position, holder, effect, hook));
            }
        }
    }
    waiting.sort_by_key(|w| (w.0, w.1));
    let ranked: Vec<Ranked> = waiting
        .iter()
        .map(|w| Ranked::new(w.0, w.1).of(w.3))
        .collect();
    // Showdown runs `Update` on everyone on the field, sorted by recorded speed, so it
    // meets a tie between them even where nothing that acts is tied, and nothing is
    // rolled.
    if handler == Handler::Update && !speed::has_tie(&ranked) {
        battle.trace_field_ties(name);
    }
    if waiting.is_empty() {
        return Ok(());
    }
    let order = battle.speed_sort(ranked, name)?;
    // A holder with two effects is in the order twice: each time, its next one acts.
    let mut done = vec![false; waiting.len()];
    for position in order {
        let next = (0..waiting.len()).find(|&i| !done[i] && waiting[i].1 == position);
        let Some(i) = next else { continue };
        done[i] = true;
        let (_, _, holder, effect, hook) = waiting[i];
        if still_has(battle, holder, effect) {
            battle.trace_handler(effect, Bearer::Pokemon(holder), handler);
            (hook.run)(battle, holder)?;
        }
    }
    Ok(())
}
