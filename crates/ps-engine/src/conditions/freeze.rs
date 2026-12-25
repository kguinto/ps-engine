//! Freeze, the status condition (`frz`), as Champions has it.
//!
//! As it starts, after its `-status` line, it sets how many times its holder can try to
//! move while frozen: 3, where Showdown's other formats have no limit. Before each move,
//! first of all that can stop one, as sleep is (Showdown's `onBeforeMove`, priority 10),
//! it counts down. At 0 its holder thaws without a roll; otherwise it rolls 1 in 4 to
//! thaw (`t3:p1a:frz:thaw`). Thawed, it says `-curestatus|p1a: Snorlax|frz|[msg]` and goes
//! on to move; still frozen, it says `cant|p1a: Snorlax|frz`, and the move isn't used.
//!
//! A move that thaws its user, such as Scald or Flare Blitz (Showdown's `defrost` flag),
//! skips the countdown and the roll, and then thaws it as it's used, just before its
//! `move` line (`onModifyMove`): `-curestatus|p1a: Snorlax|frz|[from] move: Scald`. Burn
//! Up does so only for a Fire type: a Pokémon that has lost that type by using it counts
//! down and rolls as for any other move.
//!
//! A frozen Pokémon also thaws, `-curestatus|…|frz|[msg]`, when a Fire attack hurts it
//! (`onDamagingHit`), or once an attack that thaws its target, such as Scald, is done
//! with it (`onAfterMoveSecondary`, `after_move_secondary.rs`). Showdown leaves out Polar
//! Flare there, which isn't in Champions, and turns a frozen Shaymin-Sky back to
//! Shaymin, which isn't either. Ice types can't be frozen (`type_chart.rs`), nor anyone
//! in the sun (`conditions/weather.rs`).

use ps_data::{MoveCategory, MoveFlag};

use crate::after_move_secondary::AfterMoveSecondary;
use crate::battle::Battle;
use crate::conditions::Status;
use crate::effects::{DamagingHit, Hook, Hooks};
use crate::id::status_condition;
use crate::modify_move::ModifyMove;
use crate::move_checks::BeforeMove;
use crate::{
    Arg, Effect, EffectMoment, LineKind, Moment, MoveId, PokemonId, Question, RollId, StatusId,
    StepError, TypeName,
};

/// How many times a frozen Pokémon can try to move, counting the one it surely thaws on.
const TRIES: u8 = 3;

/// What freeze does at the moments the event runner runs.
pub(crate) const EVENTS: Hooks = Hooks {
    status_start: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            battle.update_status(holder, |status| {
                if let Status::Freeze(freeze) = status {
                    freeze.time = TRIES;
                    freeze.start_time = TRIES;
                }
            });
            Ok(())
        },
    }),
    before_move: Some(BeforeMove {
        priority: 10,
        run: |battle, _, user, id| Ok(!stops_move(battle, user, id)?),
    }),
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, user, _, usable| {
            if usable.data.flags.contains(&MoveFlag::Defrost) {
                let args = vec![
                    battle.pokemon_arg(user),
                    Arg::Text(frz().as_str().into()),
                    Arg::from_effect(Effect::Move(usable.id)),
                ];
                battle.add(LineKind::CureStatus, args);
                battle.clear_status(user);
            }
            Ok(true)
        },
    }),
    after_move_secondary: Some(AfterMoveSecondary {
        priority: 0,
        run: |battle, holder, _, usable, _| {
            if usable.data.thaws_target == Some(true) {
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let usable = hit.usable;
            if usable.kind == Some(TypeName::Fire) && usable.category != MoveCategory::Status {
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// Freeze's condition, as the log names it: `frz`.
fn frz() -> crate::ConditionId {
    status_condition(StatusId::Frz)
}

/// Counts freeze down before a Pokémon moves, as Showdown's `onBeforeMove` for it in
/// Champions: thaws it if it's done or the roll says so, or says it's frozen. Says
/// whether it stopped the move.
///
/// # Errors
///
/// If the roll can't be made.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> Result<bool, StepError> {
    let defrosts = battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Defrost);
    // Burn Up thaws only a Fire type.
    let fire = battle.state.pokemon(user).types().contains(&TypeName::Fire);
    if defrosts && (id.as_str() != "burnup" || fire) {
        return Ok(false);
    }
    battle.update_status(user, |status| {
        if let Status::Freeze(freeze) = status {
            freeze.time = freeze.time.saturating_sub(1);
        }
    });
    let Some(Status::Freeze(freeze)) = battle.state.pokemon(user).status_condition() else {
        unreachable!("it's frozen");
    };
    if freeze.time == 0 || thaws(battle, user)? {
        battle.cure_status(user);
        return Ok(false);
    }
    battle.add_cant(user, Arg::Text(frz().as_str().into()));
    Ok(true)
}

/// Rolls 1 in 4 for a frozen Pokémon to thaw before it moves.
///
/// # Errors
///
/// If the roll can't be made.
fn thaws(battle: &mut Battle<'_>, user: PokemonId) -> Result<bool, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("only a Pokémon on the field moves");
    let effect = Effect::Condition(frz()).name();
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
        question: Question::Thaw,
    };
    battle.dice.chance(name, 1, 4)
}
