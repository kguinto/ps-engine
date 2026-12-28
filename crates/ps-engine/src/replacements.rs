//! Replacing Pokémon that fainted, at the end of a turn, or that a move such as U-turn
//! switched out partway through one: the step that takes the players' choices of who
//! comes in, as Showdown's `instaswitch` actions, and goes on with the turn, or to the
//! next. After Revival Blessing, it reads whom to revive instead (`revival.rs`).
//!
//! A side is asked only for the slots it has to fill (`faint.rs` marks them), and only
//! as many as it has Pokémon to bring in: the rest pass. Its choices are read slot by
//! slot from the left, as Showdown reads them, so a slot that doesn't need replacing is
//! passed over without being named, and `pass` is accepted only for a slot that can't
//! be filled. A switch is refused as in a turn (`switch_choice.rs`). `default` fills each
//! slot with the first Pokémon that can come in.
//!
//! The switches go fastest first by the Speed of the Pokémon that fainted, with ties
//! settled by `t<turn>:end:switch-order`, since the turn is still at its end. A switch
//! partway through a turn is named after the move's user, `t<turn>:after-p1a:switch-order`,
//! and once its effects have run the rest of the turn is played (`turn.rs`). Each
//! Pokémon comes in, then their effects run together, as at the start of the battle.
//! Showdown checks for waiting effects (`Update`) only after the last of them, before
//! those effects: a moment, as after any action. If a side passed for a slot while a
//! Pokémon with HP left another, it's asked again for that slot first, and the effects
//! wait for the Pokémon it brings in (`switch_request.rs`). White Herb's checks queued by
//! the move before 2026.6.17 run between that check and those effects
//! (`event_actions.rs`).
//!
//! The other side may be asked at the same time whom to revive with Revival Blessing,
//! after passing on it earlier in the turn. Showdown's switches go first, then the
//! revival, then the effects of those that came in (`revival.rs`). If those effects ask
//! for a switch, a Pokémon revived where it fainted waits in its slot, not active,
//! through that switch and the effects of the one coming in, then switches back in
//! before the moves left, or after the end of the turn.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::send_out::{self, SwitchAction};
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::{
    Choices, Moment, PokemonId, Position, SideChoice, SideId, SlotChoice, StepError,
    emergency_exit, event_actions, next_turn, revival, switch_choice, switch_in, switch_request,
    turn,
};

/// Brings in the replacements chosen for the slots marked in `slots`, then goes on with
/// the turn they stopped, or starts the next.
pub(crate) fn play(
    battle: &mut Battle<'_>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
) -> Result<(), StepError> {
    if revival::waiting(battle) {
        return revival::play(battle, choices);
    }
    // A Pokémon revived where it fainted, waiting in its slot off the field, stays there,
    // not active, until these switches and their effects are over, then switches back in.
    // Taken without a `Change`: an error ends the step, and its state isn't used after.
    let returning = battle.state.off_field_in_slot.take();
    battle.inactive_in_slot = returning;
    let played = play_switches(battle, slots, choices);
    battle.inactive_in_slot = None;
    let stop = played?;
    let Some(returning) = returning else {
        return match stop {
            Stop::Play(queue) => turn::play_queue(battle, queue),
            Stop::Asked | Stop::Ended | Stop::TurnOver | Stop::Revived => Ok(()),
        };
    };
    match stop {
        Stop::Play(queue) => revival::come_back_then_play(battle, queue, returning),
        // It keeps waiting, through the next request, or in its slot once the battle is
        // over, as Showdown leaves it.
        Stop::Asked | Stop::Ended => {
            battle.write_off_field_in_slot(returning);
            Ok(())
        }
        // Can't happen. It waits only for a request that the effects of a foe coming in
        // asked for before the moves left (`revival.rs`), so with the turn not over, and
        // every request that follows keeps it so: the turn goes on once they're in.
        Stop::TurnOver => Err(StepError::Unported(Cow::Borrowed(
            "a Pokémon revived with Revival Blessing waiting to switch back in when the turn ends",
        ))),
        // Can't happen. Its revival forgot the user that passed, and nothing between can
        // pass on another.
        Stop::Revived => Err(StepError::Unported(Cow::Borrowed(
            "a revival asked for while a Pokémon revived with Revival Blessing waits to switch back in",
        ))),
    }
}

/// Why [`play_switches`] stopped.
enum Stop {
    /// The rest of the turn is to be played now.
    Play(TurnQueue),
    /// Another switch request is waiting: the effects of a Pokémon that came in asked
    /// for one, or a side passed for a slot while a Pokémon with HP left another.
    Asked,
    /// The battle is over.
    Ended,
    /// Nothing was left of the turn: the fainted are to be replaced, or the next turn
    /// has started.
    TurnOver,
    /// A revival passed on was asked for again with the switches, and `revival.rs` went
    /// on from there.
    Revived,
}

/// Brings in the replacements, as [`play`] does, and says why it stopped: with the rest
/// of the turn to be played now, or with the step over.
fn play_switches(
    battle: &mut Battle<'_>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
) -> Result<Stop, StepError> {
    let rest = battle.state.rest_of_turn.clone();
    // A revival passed on with Revival Blessing, asked for again with these switches.
    let reviving = rest.as_ref().and_then(|rest| rest.reviving);
    let revival = reviving
        .map(|at| revival::read(battle, at, choices.side(at.side)))
        .transpose()?;
    let switches = read_switches(battle, rest.as_ref(), slots, choices, reviving)?;
    let passed = switch_request::passed(battle, slots, &switches);
    // Not ported: a revival passed on again while several Pokémon come in. One action can
    // mark two foes, as when the passing side's partner hits a foe holding an Eject
    // Button and another with Emergency Exit with one move: Eject Button looks only for
    // a mark that's `true`, while the passing user's is the move's id, and Champions'
    // Emergency Exit doesn't look at others' marks. From Showdown's source: it asks
    // again for the revival after the first `instaswitch`, before the others, since the
    // user keeps its `switchFlag` and its slot the mark; `commitChoices` puts a revival
    // chosen then ahead of the switches still queued, and the newcomers' `runSwitch`
    // comes after all of them. A side asked again for slots it passed for is asked in
    // that same request. Porting it needs the switches still to come kept in the state,
    // with the Pokémon already brought in.
    if revival == Some(None) && (switches.len() > 1 || passed.is_some()) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a revival passed on again with Revival Blessing while several Pokémon come in",
        )));
    }
    let waiting = rest
        .as_ref()
        .map(|rest| rest.entering.clone())
        .unwrap_or_default();
    battle.state.rest_of_turn = None;
    battle.update_speed()?;
    // A switch partway through the turn is named after the Pokémon whose move made it,
    // or the moment Emergency Exit acted at.
    battle.moment = match &rest {
        None => Moment::End,
        Some(rest) => match rest.cause {
            SwitchCause::ExitAtEnd => Moment::End,
            SwitchCause::Move(_) | SwitchCause::Action => Moment::After(rest.after),
            SwitchCause::ExitOnSwitchIn => Moment::SwitchIn,
        },
    };
    let switches = turn::switch_order(battle, switches)?;
    battle.add(crate::LineKind::Spacer, Vec::new());
    let mut entering = Vec::new();
    for (i, switch) in switches.iter().enumerate() {
        let position = battle
            .state
            .position(switch.user)
            .expect("it's on the field");
        battle.moment = Moment::After(position);
        // Only the Pokémon whose action it was can be leaving by its own move.
        let by = rest
            .as_ref()
            .filter(|rest| rest.after == position)
            .and_then(|rest| rest.cause.the_move());
        send_out::replace(battle, *switch, by)?;
        entering.push(switch.target);
        battle.resolve_faints(true, true)?;
        if battle.state.ended() {
            return Ok(Stop::Ended);
        }
        if i + 1 == switches.len() {
            battle.check_waiting()?;
        }
    }
    if let Some(at) = reviving {
        let rest = rest.expect("a revival is asked for partway through the turn");
        entering.extend(waiting);
        revival::after_switches(battle, at, rest.queue, entering, revival.flatten())?;
        return Ok(Stop::Revived);
    }
    if let Some(passed) = passed {
        let mut kept = rest.expect("only a Pokémon marked to switch out leaves with HP");
        kept.entering.extend(entering);
        battle.state.rest_of_turn = Some(kept);
        battle.state.progress = Progress::Switch(passed);
        return Ok(Stop::Asked);
    }
    entering.extend(waiting);
    // White Herb's checks queued by the move before 2026.6.17 run now, after the switch
    // lines and before the effects of those coming in, whose `runSwitch` action Showdown
    // queues behind them (`event_actions.rs`).
    let mut rest = rest;
    if event_actions::run_kept(battle, rest.as_mut().map(|rest| &mut rest.queue))? {
        return Ok(Stop::Ended);
    }
    let before: Vec<(PokemonId, u16)> = entering
        .iter()
        .map(|id| (*id, battle.state.pokemon(*id).hp()))
        .collect();
    // With nothing left of the turn, Showdown's queue is empty once their `runSwitch`
    // actions are taken from it.
    battle.nothing_queued = rest.as_ref().is_none_or(|rest| rest.turn_ended);
    switch_in::run(battle, &entering)?;
    battle.nothing_queued = false;
    if battle.state.ended() {
        return Ok(Stop::Ended);
    }
    battle.resolve_faints(true, true)?;
    if battle.state.ended() {
        return Ok(Stop::Ended);
    }
    let queue = rest.filter(|rest| !rest.turn_ended).map(|rest| rest.queue);
    // With nothing left of the turn, Showdown marks the fainted to be replaced before
    // the `EmergencyExit` event.
    let fainted = if queue.is_none() {
        battle.mark_for_replacement()
    } else {
        None
    };
    if emergency_exit::after_switch_in(battle, &before, queue.clone(), fainted)? {
        return Ok(Stop::Asked);
    }
    if let Some(queue) = queue {
        return Ok(Stop::Play(queue));
    }
    if let Some(slots) = fainted {
        battle.state.progress = Progress::Switch(slots);
        return Ok(Stop::TurnOver);
    }
    next_turn::begin(battle)?;
    Ok(Stop::TurnOver)
}

/// Every side's replacements, but for the side of the Pokémon at `reviving`, if any,
/// which is asked whom to revive instead.
fn read_switches(
    battle: &Battle<'_>,
    rest: Option<&RestOfTurn>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
    reviving: Option<Position>,
) -> Result<Vec<SwitchAction>, StepError> {
    let mut switches = Vec::new();
    for side in SideId::ALL {
        if reviving.is_some_and(|at| at.side == side) {
            continue;
        }
        // Pokémon that switches still to come will bring in are taken.
        let queued: Vec<u8> = rest
            .iter()
            .flat_map(|rest| &rest.queue.switches)
            .filter(|switch| switch.target.side == side)
            .map(|switch| place(battle, switch.target))
            .collect();
        switches.extend(read_side(
            battle,
            side,
            slots[side.index()],
            choices.side(side),
            queued,
        )?);
    }
    Ok(switches)
}

/// One side's replacements, read as Showdown's `choose` reads them in a switch request.
/// `queued` are the places in the lineup of the Pokémon that switches still to come
/// will bring in, which can't be chosen.
fn read_side(
    battle: &Battle<'_>,
    side: SideId,
    flags: [bool; 2],
    choice: Option<&SideChoice>,
    queued: Vec<u8>,
) -> Result<Vec<SwitchAction>, StepError> {
    let invalid = |why: String| StepError::InvalidChoice(format!("{side}: {why}"));
    if !flags.contains(&true) {
        return match choice {
            None => Ok(Vec::new()),
            Some(_) => Err(invalid(
                "it has nothing to choose: the other side is choosing".to_owned(),
            )),
        };
    }
    let list = match choice {
        Some(SideChoice::Slots(list)) => list,
        Some(SideChoice::Team(_)) => {
            return Err(invalid(
                "it can only choose a team at team preview".to_owned(),
            ));
        }
        None => return Err(invalid("it has to choose who comes in".to_owned())),
    };
    let active = battle.state.active_per_side();
    if list.len() > active {
        return Err(invalid(format!(
            "it chose for {} Pokémon, but has {active} slots",
            list.len()
        )));
    }
    let flagged = flags.iter().filter(|&&f| f).count();
    let bench = bench(battle, side).len();
    let mut chooser = Chooser {
        battle,
        side,
        flags,
        index: 0,
        switches_left: flagged.min(bench),
        passes_left: flagged - flagged.min(bench),
        chosen: queued,
        actions: Vec::new(),
    };
    for &slot in list {
        match slot {
            SlotChoice::Pass => chooser.pass()?,
            SlotChoice::Switch(place) => chooser.switch(Some(place))?,
            // A side's automatic choice alone fills every slot that has to be; in a list,
            // it fills the next.
            SlotChoice::Default if list.len() == 1 => {
                while chooser.switches_left > 0 {
                    chooser.switch(None)?;
                }
            }
            SlotChoice::Default => chooser.switch(None)?,
            SlotChoice::Move { .. } => {
                return Err(invalid(
                    "it has to choose who comes in, not a move".to_owned(),
                ));
            }
        }
    }
    if chooser.switches_left > 0 {
        return Err(invalid(
            "it has to choose who replaces each Pokémon it can".to_owned(),
        ));
    }
    Ok(chooser.actions)
}

/// A side's choices so far, slot by slot from the left: Showdown's `choice`.
struct Chooser<'b, 'a> {
    battle: &'b Battle<'a>,
    side: SideId,
    flags: [bool; 2],
    /// The slot the next choice is for.
    index: usize,
    switches_left: usize,
    passes_left: usize,
    /// The places in the lineup of the Pokémon chosen to come in.
    chosen: Vec<u8>,
    actions: Vec<SwitchAction>,
}

impl Chooser<'_, '_> {
    fn position(&self) -> Position {
        Position::new(self.side, self.battle.state.slots()[self.index])
    }

    fn invalid(&self, why: &str) -> StepError {
        StepError::InvalidChoice(format!("{}: {why}", self.side))
    }

    /// A slot that doesn't have to be filled passes, or one that can't be.
    fn pass(&mut self) -> Result<(), StepError> {
        if self.index >= self.battle.state.active_per_side() {
            return Err(self.invalid("it chose for more slots than it has"));
        }
        if self.flags[self.index] {
            if self.passes_left == 0 {
                return Err(self.invalid("it has to bring a Pokémon in to replace the one there"));
            }
            self.passes_left -= 1;
        }
        self.index += 1;
        Ok(())
    }

    /// Fills the next slot that has to be filled, with the Pokémon at `place` in the
    /// lineup, or with the first that can come in.
    fn switch(&mut self, place: Option<u8>) -> Result<(), StepError> {
        while self.index < self.battle.state.active_per_side() && !self.flags[self.index] {
            self.index += 1;
        }
        if self.index >= self.battle.state.active_per_side() {
            return Err(self.invalid("it chose more switches than it has slots to fill"));
        }
        let position = self.position();
        let place = match place {
            Some(place) => place,
            None if self.switches_left == 0 => return self.pass(),
            // Showdown looks past the end of the lineup when every Pokémon left is
            // taken by a switch still to come.
            None => *bench(self.battle, self.side)
                .iter()
                .find(|place| !self.chosen.contains(place))
                .ok_or_else(|| self.invalid("it has nobody left to bring in"))?,
        };
        let target = switch_choice::read_switch(self.battle, position, place, &self.chosen)?;
        if self.switches_left == 0 {
            return Err(self.invalid("it chose more switches than it has Pokémon to bring in"));
        }
        self.switches_left -= 1;
        self.chosen.push(place);
        let user = self
            .battle
            .state
            .at(position)
            .expect("a fainted Pokémon is there");
        self.actions.push(SwitchAction { user, target });
        self.index += 1;
        Ok(())
    }
}

/// The place of a Pokémon in its side's lineup.
fn place(battle: &Battle<'_>, id: PokemonId) -> u8 {
    let lineup = battle.state.side(id.side).lineup();
    let place = lineup
        .iter()
        .position(|&index| index == id.index)
        .expect("it's in its side's lineup");
    u8::try_from(place).expect("a lineup has at most 6")
}

/// The places in a side's lineup of the Pokémon off the field that can come in.
fn bench(battle: &Battle<'_>, side: SideId) -> Vec<u8> {
    let lineup = battle.state.side(side).lineup();
    (battle.state.active_per_side()..lineup.len())
        .filter(|&place| {
            let id = PokemonId {
                side,
                index: lineup[place],
            };
            !battle.fainted(id)
        })
        .map(|place| u8::try_from(place).expect("a lineup has at most 6"))
        .collect()
}
