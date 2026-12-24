//! Moves that switch their user out partway through the turn, such as U-turn, Volt
//! Switch and Flip Turn: Showdown's `switchFlag` and its mid-turn switch request.
//!
//! An attack with `selfSwitch` that hits marks its user to switch out, if the user
//! still has HP and its side has someone to bring in. A user that faints before its
//! action is over doesn't switch, as Showdown's `faint` clears the mark.
//!
//! Once the move's action is over, after the check for waiting effects that ends every
//! action, Showdown gives Pursuit its chance, which checks for waiting effects again,
//! though Champions has no Pursuit. Then it asks the user's player who
//! comes in, and the other player waits. The turn stops there: the step ends with the
//! moves still to come kept in the state, in the order Showdown's queue has them, with
//! their fractions of priority (`RestOfTurn`). The step that takes the choice brings the
//! Pokémon in as a replacement (`replacements.rs`), its switch line naming the move
//! (`[from] U-turn`), with its rolls named after the move's user
//! (`t1:after-p1a:switch-order`), and then plays the rest of the turn (`turn.rs`).
//!
//! Revival Blessing uses the same request to ask which fainted Pokémon to revive
//! (`moves/revivalblessing.rs`): its user is marked whether or not anyone can come in,
//! and Pursuit gets no chance, since the user stays.
//!
//! Parting Shot marks its user from its code, only if it lowered a stat
//! (`moves/partingshot.rs`), and Chilly Reception after setting the snow
//! (`moves/chillyreception.rs`).
//!
//! Baton Pass and Shed Tail mark their users too (`moves/batonpass.rs`,
//! `moves/shedtail.rs`). Their `self` effect sets Showdown's `skipPursuit`, so Pursuit
//! gets no chance and there's no check for waiting effects before the request. The
//! Pokémon chosen gets what they pass on as it comes in (`send_out.rs`).

use ps_data::SelfSwitch;

use crate::battle::Battle;
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::use_move::MoveAction;
use crate::{MoveId, PokemonId, Slot, StepError};

impl Battle<'_> {
    /// Marks a Pokémon to switch out once its move's action is over, if it still has HP
    /// and its side has someone to bring in.
    pub(crate) fn switch_out(&mut self, user: PokemonId, id: MoveId) {
        if self.state.pokemon(user).hp() > 0 && self.can_bring_in(user.side) {
            self.switching_out = Some((user, id));
        }
    }

    /// Marks a Pokémon that used Revival Blessing to be asked who it revives once its
    /// action is over. Showdown marks it as switching out, whoever can come in.
    pub(crate) fn revive_later(&mut self, user: PokemonId) {
        if self.state.pokemon(user).hp() > 0 {
            self.switching_out = Some((user, revival_blessing()));
        }
    }
}

/// What a move that switches its user out passes on to the Pokémon that comes in, if
/// anything: Baton Pass's stat stages and conditions, or Shed Tail's substitute.
pub(crate) fn passes(battle: &Battle<'_>, source: MoveId) -> Option<SelfSwitch> {
    match battle.patch.moves[source.as_str()].self_switch {
        Some(passed @ (SelfSwitch::CopyVolatile | SelfSwitch::ShedTail)) => Some(passed),
        _ => None,
    }
}

/// Revival Blessing, which uses the switch request to pick whom to revive.
pub(crate) fn revival_blessing() -> MoveId {
    MoveId::new("revivalblessing").expect("Revival Blessing is a move")
}

/// After an action, stops the turn to ask who replaces a Pokémon its move switched out,
/// keeping `actions`, the moves still to come. Says whether it stopped.
pub(crate) fn stop(
    battle: &mut Battle<'_>,
    actions: &[(MoveAction, i8)],
) -> Result<bool, StepError> {
    let Some((user, source)) = battle.switching_out.take() else {
        return Ok(false);
    };
    let Some(position) = battle.state.position(user) else {
        return Ok(false);
    };
    let reviving = source == revival_blessing();
    if battle.state.pokemon(user).hp() == 0 || !(reviving || battle.can_bring_in(user.side)) {
        return Ok(false);
    }
    // Pursuit's chance, then the check for waiting effects after it. Showdown skips it
    // for Revival Blessing, whose user doesn't leave, and for Baton Pass and Shed Tail.
    if !reviving && passes(battle, source).is_none() {
        battle.check_waiting()?;
    }
    let mut slots = [[false; 2]; 2];
    let slot = match position.slot {
        Slot::A => 0,
        Slot::B => 1,
    };
    slots[user.side.index()][slot] = true;
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        queue: TurnQueue {
            moves: actions.to_vec(),
            ..TurnQueue::default()
        },
        turn_ended: false,
        after: position,
        cause: SwitchCause::Move(source),
    });
    Ok(true)
}
