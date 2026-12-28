//! Actions of the turn that run an event on one Pokémon: Showdown's `event` choice. Only
//! White Herb adds them, before 2026.6.17, when Champions' `onAnyAfterMove` queues a
//! `WhiteHerb` event at order 99 after every move while its holder is on the field
//! (`effects/items/whiteherb.rs`).
//!
//! Order 99 puts them ahead of every move and switch still to come, but behind a
//! switch a player chooses partway through the turn (order 3): so they run once the
//! move's action is over, with its faints, its check for waiting effects and any
//! switch request it ends with, and after the switch lines of the Pokémon that request
//! brings in, but before their effects of coming in, whose `runSwitch` action (order
//! 101) is queued behind them (`replacements.rs`). Each action is followed by its own
//! check for waiting effects (`Update`), a moment named after the holder
//! (`t1:after-p2a`), and the moves still to come are sorted again only after the last
//! of them, at that moment, as Showdown sorts its queue only when a move is next.
//!
//! Showdown's `insertChoice` puts each new action among those already queued by the
//! holder's Speed at that time, fastest first, without sorting them again. One tied
//! with another holder's goes at a random place among them; the harness doesn't name
//! that pick, so the engine stops with an error naming it. Ties with the same holder's
//! own actions, as when Dancer uses a move again in the action, change nothing.
//!
//! A holder that leaves the field before its action has the action taken away, as
//! Showdown's `switchIn` cancels every action of the Pokémon going out. One that
//! fainted keeps it, and the action runs but finds no item to use.
//!
//! Only a move run as an action of the turn queues one, since Showdown runs `AfterMove`
//! only in `runMove`: a chosen move, Encore's or not, one moved up by Instruct or moved
//! last by Quash, and a move Dancer uses again inside that action. A move used from
//! inside another, as Copycat's or one Magic Bounce sends back, runs through `useMove`
//! and queues nothing of its own. Neither do the actions Encore adds for Counter, Mirror
//! Coat or Focus Punch (`beforeTurnMove` and `priorityChargeMove`), which run a callback
//! and no move. Champions has no Pursuit (ps-data has no `data/moves/pursuit.json`),
//! the one move Showdown runs outside an action of its own, so in the engine every
//! check is queued inside a move's action in `turn.rs`, and runs right after it. If one
//! is still queued as another move starts or as the turn ends, the engine stops with an
//! error naming it, rather than run it in the wrong place.
//!
//! The actions still to come are kept in saved state when a switch request stops the
//! turn (`TurnQueue`). Not ported, each stopping with an error naming it: actions queued
//! behind a move moved up to go next (order 3, as after Instruct), or behind Counter's
//! or Mirror Coat's action of its own after Encore (order 5), which both go first, and
//! a switch request for Revival Blessing with actions waiting.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects::white_herb_queued_check;
use crate::state::TurnQueue;
use crate::{Moment, PokemonId, StepError, speed};

/// A queued White Herb check: its holder, and the holder's Speed for ordering when it
/// was queued, which places the actions queued after it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HerbCheck {
    pub holder: PokemonId,
    speed: i32,
}

impl Battle<'_> {
    /// Queues White Herb's check for `holder`, as Showdown's `insertChoice` places it
    /// among the checks already queued.
    pub(crate) fn queue_herb_check(&mut self, holder: PokemonId) -> Result<(), StepError> {
        let speed = speed::action_speed(self, holder)?;
        let first = self
            .herb_checks
            .iter()
            .position(|queued| queued.speed <= speed)
            .unwrap_or(self.herb_checks.len());
        let last = self
            .herb_checks
            .iter()
            .position(|queued| queued.speed < speed)
            .unwrap_or(self.herb_checks.len());
        if self.herb_checks[first..last]
            .iter()
            .any(|queued| queued.holder != holder)
        {
            return Err(StepError::Unported(Cow::Borrowed(
                "where White Herb's queued check goes among others tied with it, before 2026.6.17",
            )));
        }
        self.herb_checks.insert(first, HerbCheck { holder, speed });
        Ok(())
    }

    /// The holders of the White Herb checks queued, in order.
    pub(crate) fn queued_herb_checks(&self) -> Vec<PokemonId> {
        self.herb_checks
            .iter()
            .map(|queued| queued.holder)
            .collect()
    }
}

/// Runs the White Herb checks queued after a move's action, each as an action of its own,
/// then says whether the battle is over. `goes_first` is whether a move moved up to
/// go next, or Counter's or Mirror Coat's own action after Encore, is waiting: those go
/// first, which isn't ported.
pub(crate) fn run_queued(battle: &mut Battle<'_>, goes_first: bool) -> Result<bool, StepError> {
    if battle.herb_checks.is_empty() {
        return Ok(false);
    }
    if goes_first {
        return Err(StepError::Unported(Cow::Borrowed(
            "White Herb's queued check behind an action that goes next, before 2026.6.17",
        )));
    }
    let holders = battle.queued_herb_checks();
    battle.herb_checks.clear();
    run(battle, &holders)
}

/// Returns an error naming `place` if a White Herb check is still queued there, as when
/// a move run outside the turn's move actions queued it: it would otherwise run after
/// the next move, in the wrong place.
pub(crate) fn none_queued(battle: &Battle<'_>, place: &'static str) -> Result<(), StepError> {
    if battle.herb_checks.is_empty() {
        Ok(())
    } else {
        Err(StepError::Unported(Cow::Owned(format!(
            "White Herb's queued check still waiting {place}, before 2026.6.17"
        ))))
    }
}

/// Runs the White Herb checks kept with the rest of a turn that stopped for a switch,
/// taking them from it, and says whether the battle is over.
pub(crate) fn run_kept(
    battle: &mut Battle<'_>,
    queue: Option<&mut TurnQueue>,
) -> Result<bool, StepError> {
    let Some(queue) = queue else {
        return Ok(false);
    };
    let holders = std::mem::take(&mut queue.white_herb_checks);
    run(battle, &holders)
}

/// Runs White Herb checks in order, each as an action followed by its check for waiting
/// effects, and says whether the battle is over.
fn run(battle: &mut Battle<'_>, holders: &[PokemonId]) -> Result<bool, StepError> {
    for &holder in holders {
        let Some(at) = battle.state.position(holder) else {
            continue;
        };
        battle.moment = Moment::After(at);
        white_herb_queued_check(battle, holder)?;
        if battle.after_action()? {
            return Ok(true);
        }
    }
    Ok(false)
}
