//! Sleep, the status condition (`slp`), as Champions has it.
//!
//! As it starts, after its `-status` line, it rolls how many times its holder will try to
//! move before it wakes: 2 or 3, with 3 twice as likely, where Showdown's other formats
//! roll 2 to 4. Rest then sets it to 3 (`moves/rest.rs`). Before each move, first of all
//! that can stop one, it counts down, twice with Early Bird. At 0 its holder wakes,
//! `-curestatus|p1a: Snorlax|slp|[msg]`, and goes on to move; otherwise it says
//! `cant|p1a: Snorlax|slp`, and the move isn't used, unless its data marks it as one that
//! can be used while asleep (`sleepUsable`), as Snore's does.
//!
//! The roll is named after its holder's position: `t3:p2a:slp:turns`.

use crate::battle::Battle;
use crate::conditions::Status;
use crate::effects::{Hook, Hooks};
use crate::id::status_condition;
use crate::move_checks::BeforeMove;
use crate::{
    Arg, Effect, EffectMoment, Moment, MoveId, PokemonId, Question, RollId, RollValue, StatusId,
    StepError,
};

/// Rolls how long a Pokémon that has just fallen asleep sleeps: Showdown's `onStart` for
/// it, after its line.
///
/// # Errors
///
/// If the roll can't be made.
fn start(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let position = battle
        .state
        .position(holder)
        .expect("only a Pokémon on the field falls asleep");
    let effect = Effect::Condition(status_condition(StatusId::Slp)).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect,
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence: battle.count_use(position, effect),
        question: Question::Turns,
    };
    let list = [2, 3, 3].map(RollValue::Number);
    let RollValue::Number(time) = battle.dice.sample(name, &list)? else {
        unreachable!("only numbers are listed");
    };
    set_time(battle, holder, time);
    Ok(())
}

/// Sets how many more times a sleeping Pokémon will try to move before it wakes, and
/// what that started at.
pub(crate) fn set_time(battle: &mut Battle<'_>, holder: PokemonId, time: u8) {
    battle.update_status(holder, |status| {
        if let Status::Sleep(sleep) = status {
            sleep.time = time;
            sleep.start_time = time;
        }
    });
}

/// What sleep does at the moments the event runner runs: it rolls how long it lasts as
/// it starts (`onStart`, `set_status.rs`), and counts down before its holder moves
/// (`onBeforeMove`, priority 10), first of the handlers that can stop the move once
/// Chilly Reception's mark has spoken (`move_checks.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    status_start: Some(Hook {
        priority: 0,
        run: start,
    }),
    before_move: Some(BeforeMove {
        priority: 10,
        run: |battle, _, user, id| Ok(!stops_move(battle, user, id)),
    }),
    ..Hooks::NONE
};

/// Counts sleep down before a Pokémon moves, as Showdown's `onBeforeMove` for it: wakes
/// it if it's done, or says it's asleep and stops the move, unless the move can be used
/// while asleep. Says whether it stopped it.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    let early_bird = battle.ability_works(user, "earlybird");
    let by = if early_bird { 2 } else { 1 };
    battle.update_status(user, |status| {
        if let Status::Sleep(sleep) = status {
            sleep.time = sleep.time.saturating_sub(by);
        }
    });
    let Some(Status::Sleep(sleep)) = battle.state.pokemon(user).status_condition() else {
        unreachable!("it's asleep");
    };
    if sleep.time == 0 {
        battle.cure_status(user);
        return false;
    }
    battle.add_cant(user, Arg::Text("slp".into()));
    battle.patch.moves[id.as_str()].sleep_usable != Some(true)
}
