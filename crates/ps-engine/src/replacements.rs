//! Replacing Pokémon that fainted, at the end of a turn, or that a move such as U-turn
//! switched out partway through one: the step that takes the players' choices of who
//! comes in, as Showdown's `instaswitch` actions, and goes on with the turn, or to the
//! next. After Revival Blessing, it reads whom to revive instead (`revival.rs`).
//!
//! A side is asked only for the slots it has to fill (`faint.rs` marks them), and only
//! as many as it has Pokémon to bring in: the rest pass. Its choices are read slot by
//! slot from the left, as Showdown reads them, so a slot that doesn't need replacing is
//! passed over without being named, and `pass` is accepted only for a slot that can't
//! be filled. A switch is refused as in a turn (`turn_choice.rs`). `default` fills each
//! slot with the first Pokémon that can come in.
//!
//! The switches go fastest first by the Speed of the Pokémon that fainted, with ties
//! settled by `t<turn>:end:switch-order`, since the turn is still at its end. A switch
//! partway through a turn is named after the move's user, `t<turn>:after-p1a:switch-order`,
//! and once its effects have run the rest of the turn is played (`turn.rs`). Each
//! Pokémon comes in, then their effects run together, as at the start of the battle.
//! Showdown checks for waiting effects (`Update`) only after the last of them, before
//! those effects: a moment, as after any action.

use crate::battle::Battle;
use crate::send_out::{self, SwitchAction};
use crate::state::Progress;
use crate::{
    Choices, Moment, PokemonId, Position, SideChoice, SideId, SlotChoice, StepError, next_turn,
    revival, switch_in, turn, turn_choice,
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
    let mut switches = Vec::new();
    for side in SideId::ALL {
        switches.extend(read_side(
            battle,
            side,
            slots[side.index()],
            choices.side(side),
        )?);
    }
    battle.update_speed();
    // A switch partway through the turn is named after the Pokémon whose move made it.
    let rest = battle.state.rest_of_turn.take();
    battle.moment = rest
        .as_ref()
        .map_or(Moment::End, |rest| Moment::After(rest.after));
    let switches = turn::switch_order(battle, switches)?;
    battle.add(crate::LineKind::Spacer, Vec::new());
    let mut entering = Vec::new();
    for (i, switch) in switches.iter().enumerate() {
        let position = battle
            .state
            .position(switch.user)
            .expect("it's on the field");
        battle.moment = Moment::After(position);
        send_out::replace(battle, *switch, rest.as_ref().map(|rest| rest.source));
        entering.push(switch.target);
        battle.resolve_faints(true, true);
        if battle.state.ended() {
            return Ok(());
        }
        if i + 1 == switches.len() {
            battle.check_waiting()?;
        }
    }
    switch_in::run(battle, &entering)?;
    if battle.state.ended() {
        return Ok(());
    }
    battle.resolve_faints(true, true);
    if battle.state.ended() {
        return Ok(());
    }
    if let Some(rest) = rest {
        return turn::play_moves(battle, rest.moves);
    }
    if let Some(slots) = battle.mark_for_replacement() {
        battle.state.progress = Progress::Switch(slots);
        return Ok(());
    }
    next_turn::begin(battle)
}

/// One side's replacements, read as Showdown's `choose` reads them in a switch request.
fn read_side(
    battle: &Battle<'_>,
    side: SideId,
    flags: [bool; 2],
    choice: Option<&SideChoice>,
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
        chosen: Vec::new(),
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
            None => *bench(self.battle, self.side)
                .iter()
                .find(|place| !self.chosen.contains(place))
                .expect("there's someone to bring in while a switch is left"),
        };
        let target = turn_choice::read_switch(self.battle, position, place, &self.chosen)?;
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
