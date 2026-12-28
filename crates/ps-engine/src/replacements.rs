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
//! wait for the Pokémon it brings in (`switch_request.rs`).
//!
//! The other side may be asked at the same time whom to revive with Revival Blessing,
//! after passing on it earlier in the turn. Showdown's switches go first, then the
//! revival, then the effects of those that came in (`revival.rs`). If those effects ask
//! for a switch, a Pokémon revived where it fainted waits in its slot, not active,
//! through that switch and the effects of the one coming in, then switches back in
//! before the moves left, or after the end of the turn.
//!
//! A Pokémon switched out loses the actions it had left in the turn, as Showdown's
//! `switchIn` cancels them, so it doesn't act if it's brought back in later in the turn.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::send_out::{self, SwitchAction};
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::{
    Choices, Moment, MoveId, PokemonId, Position, SideChoice, SideId, SlotChoice, StepError,
    emergency_exit, next_turn, revival, revivals_at_once, switch_choice, switch_in, switch_request,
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
    if revivals_at_once::waiting(battle) {
        return revivals_at_once::play(battle, choices);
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
    let mut rest = battle.state.rest_of_turn.clone();
    // A revival passed on with Revival Blessing, asked for again with these switches.
    let reviving = rest.as_ref().and_then(|rest| rest.reviving);
    let revival = reviving
        .map(|at| revival::read(battle, at, choices.side(at.side)))
        .transpose()?;
    // Or one chosen in an earlier request of this switch, still to come.
    let chosen = rest.as_ref().and_then(|rest| rest.revived);
    let switches = read_switches(battle, rest.as_ref(), slots, choices, reviving)?;
    let passed = switch_request::passed(battle, slots, &switches);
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
    let mut switches = with_moves(battle, rest.as_ref(), switches);
    // A player who passed on reviving again is asked again after the first switch, as
    // Showdown checks for a switch request after each `instaswitch`; the others wait.
    let pending = if revival == Some(None) && switches.len() > 1 {
        switches.split_off(1)
    } else {
        Vec::new()
    };
    let mut entering = Vec::new();
    if replace_in_order(battle, &switches, pending.is_empty(), &mut entering)? {
        return Ok(Stop::Ended);
    }
    if let Some(rest) = rest.as_mut() {
        cancel_actions(&mut rest.queue, &switches);
    }
    let revived = revival.flatten();
    // A side asked again for slots it passed for is asked before a revival chosen in this
    // request, which Showdown keeps in its queue, after the switch the side chooses.
    if let (Some(at), Some(revived), Some(passed)) = (reviving, revived, passed) {
        let mut kept = rest.expect("a revival is asked for partway through the turn");
        kept.entering.extend(entering);
        kept.reviving = None;
        kept.revived = Some((at, revived));
        battle.state.rest_of_turn = Some(kept);
        battle.state.progress = Progress::Switch(passed);
        return Ok(Stop::Asked);
    }
    if let Some((at, revived)) = chosen {
        let rest = rest.expect("a revival is asked for partway through the turn");
        entering.extend(waiting);
        revival::after_switches(battle, at, rest.queue, entering, Vec::new(), Some(revived))?;
        return Ok(Stop::Revived);
    }
    if let Some(at) = reviving {
        let rest = rest.expect("a revival is asked for partway through the turn");
        entering.extend(waiting);
        return revive_after_switches(battle, at, rest, entering, pending, revived, passed);
    }
    if let Some(passed) = passed {
        let mut kept = rest.expect("only a Pokémon marked to switch out leaves with HP");
        kept.entering.extend(entering);
        battle.state.rest_of_turn = Some(kept);
        battle.state.progress = Progress::Switch(passed);
        return Ok(Stop::Asked);
    }
    entering.extend(waiting);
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

/// Each switch with the move that switched out the Pokémon leaving, if any: only the
/// Pokémon whose action it was can be leaving by its own move.
fn with_moves(
    battle: &Battle<'_>,
    rest: Option<&RestOfTurn>,
    switches: Vec<SwitchAction>,
) -> Vec<(SwitchAction, Option<MoveId>)> {
    switches
        .into_iter()
        .map(|switch| {
            let position = battle.state.position(switch.user);
            let by = rest
                .filter(|rest| Some(rest.after) == position)
                .and_then(|rest| rest.cause.the_move());
            (switch, by)
        })
        .collect()
}

/// Goes on after the switches asked for together with a revival passed on, by the
/// Pokémon at `at`: to the revival, or to asking again a player who passed again
/// (`revival.rs`), with `pending` the switches still to come.
fn revive_after_switches(
    battle: &mut Battle<'_>,
    at: Position,
    rest: RestOfTurn,
    entering: Vec<PokemonId>,
    pending: Vec<(SwitchAction, Option<MoveId>)>,
    revived: Option<PokemonId>,
    passed: Option<[[bool; 2]; 2]>,
) -> Result<Stop, StepError> {
    // A side asked again for slots it passed for is asked in the same request as
    // the player who passed on reviving again, as Showdown's `runAction` finds both
    // marked after the switch.
    if let (None, Some(mut again)) = (revived, passed) {
        let slot = battle
            .state
            .slots()
            .iter()
            .position(|&slot| slot == at.slot)
            .expect("Revival Blessing's user is on the field");
        again[at.side.index()][slot] = true;
        battle.revival_passed = battle.state.at(at);
        battle.state.progress = Progress::Switch(again);
        battle.state.rest_of_turn = Some(RestOfTurn {
            entering,
            reviving: Some(at),
            ..rest
        });
        return Ok(Stop::Asked);
    }
    revival::after_switches(battle, at, rest.queue, entering, pending, revived)?;
    Ok(Stop::Revived)
}

/// Makes the switches in `switches`, in order, each with the move that switched out the
/// Pokémon leaving, if any, adding those coming in to `entering`, as Showdown's
/// `instaswitch` actions. It checks for waiting effects (`Update`) after the last only if
/// `update` says so: Showdown skips it when another `instaswitch` comes next. Says
/// whether the battle ended.
pub(crate) fn replace_in_order(
    battle: &mut Battle<'_>,
    switches: &[(SwitchAction, Option<MoveId>)],
    update: bool,
    entering: &mut Vec<PokemonId>,
) -> Result<bool, StepError> {
    for (i, &(switch, by)) in switches.iter().enumerate() {
        let position = battle
            .state
            .position(switch.user)
            .expect("it's on the field");
        battle.moment = Moment::After(position);
        send_out::replace(battle, switch, by)?;
        entering.push(switch.target);
        battle.resolve_faints(true, true)?;
        if battle.state.ended() {
            return Ok(true);
        }
        if update && i + 1 == switches.len() {
            battle.check_waiting()?;
        }
    }
    Ok(false)
}

/// Drops from `queue` the actions of the Pokémon that `switches` switched out, as
/// Showdown's `switchIn` cancels those of the Pokémon leaving, so that one brought back
/// in later in the turn, when its side is asked again for a slot it passed for, doesn't
/// act.
pub(crate) fn cancel_actions(queue: &mut TurnQueue, switches: &[(SwitchAction, Option<MoveId>)]) {
    let left = |id: &PokemonId| switches.iter().any(|(switch, _)| switch.user == *id);
    queue.moves.retain(|(action, _)| !left(&action.user));
    queue.switches.retain(|switch| !left(&switch.user));
    queue.megas.retain(|id| !left(id));
    queue.charges.retain(|id| !left(id));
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
