//! Encore: its target can use only the move it used last, for three turns.
//!
//! It fails, `-fail`, on a target that has it already. Effects that keep conditions off,
//! such as Aroma Veil, are asked next (`status_guards.rs`). The condition is then started,
//! and numbered, but fails at once as Showdown's `onStart` does if the target hasn't used
//! a move since it came in, if that move is marked `failencore`, as Encore itself,
//! Sleep Talk, Copycat, Transform and Struggle are, or if the target doesn't have it or
//! has no PP left for it. Otherwise it says `-start|p2a: Snorlax|Encore` and keeps the
//! move (Showdown's `effectState.move`).
//!
//! It lasts 3 turns, counting the one it starts in, or 4 if its target has no move to
//! come this turn. Champions' Encore also changes a move still to come this turn
//! ([`change_action`]): unless the target's chosen move is the encored one, or it holds
//! a Mental Herb that works, its action is replaced by one for the encored move, as
//! Showdown's `changeAction` does, aimed at a foe at random rather than where the old
//! one was. The new action is placed again as the queue is next sorted, by the encored
//! move's priority, and gets its own fraction of priority, which may roll Quick Claw
//! (`move_priority.rs`). If the encored move does something of its own before the
//! turn's moves, as Focus Punch and Counter do, that happens next, once Encore's action
//! is over ([`run_charges`]). Showdown's `onOverrideAction`, which elsewhere changes the
//! move as it's used, is taken away in Champions.
//!
//! While it's there, as each turn starts, every other move of its holder is disabled:
//! Showdown's `onDisableMove`, in the `DisableMove` event (`disable_move.rs`), so the
//! request marks them, and a holder whose encored move is disabled too, as by a Choice
//! lock into another move, Struggles (`moves/struggle.rs`). It isn't a lock
//! (`options/lock.rs`): its holder can still switch out.
//!
//! At the end of the turn, in step 16 (`end_of_turn.rs`), it counts down, saying
//! `-end|p2a: Snorlax|Encore` when it runs out, and ends the same way if its holder has
//! no PP left for the move (`onResidual`). Mental Herb ends it too. Baton Pass leaves it
//! behind (Showdown's `noCopy`).
//!
//! It also holds the state struct [`Encore`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use ps_data::MoveFlag;
use serde::{Deserialize, Serialize};

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::effects::Hooks;
use crate::move_priority;
use crate::trace::Bearer;
use crate::use_move::Chosen;
use crate::{Arg, ItemId, LineKind, Moment, MoveId, PokemonId, StepError, Visibility};

/// Its id, as the move's and the condition's.
const ID: &str = "encore";

/// How many turns it lasts, counting the one it starts in, if its target still has a
/// move to come this turn.
const TURNS: u8 = 3;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        // Showdown's `addVolatile` fails on a Pokémon that has it already.
        if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) =
            battle.volatile_refused(target, ID, user, crate::Effect::Move(id()))?
        {
            return Ok(refusal.into());
        }
        let will_move = battle.will_move(target);
        let turns = if will_move { TURNS } else { TURNS + 1 };
        // The condition is numbered as it's added, even if its `onStart` fails.
        let Some(encored) = encorable(battle, target) else {
            battle.start_volatile(
                target,
                Volatile::Encore(Encore { move_id: id() }),
                Some(TURNS),
            );
            battle.remove_condition(At::Volatile(target, ID));
            return Ok(HitOutcome::Failed);
        };
        let condition = Volatile::Encore(Encore { move_id: encored });
        battle.start_volatile(target, condition, Some(turns));
        battle.add(
            LineKind::VolatileStart,
            vec![battle.pokemon_arg(target), Arg::Text("Encore".into())],
        );
        if will_move {
            change_action(battle, target, encored)?;
        }
        Ok(HitOutcome::Did)
    },
};

/// What the condition does at the moments the event runner runs: it disables every
/// other move of its holder as the turn starts.
pub(crate) const EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        let Some(encored) = encored(battle, pokemon) else {
            return Ok(());
        };
        let slots = battle.state.pokemon(pokemon).moves();
        if !slots.iter().any(|slot| slot.id == encored) {
            return Ok(());
        }
        for slot in slots {
            if slot.id != encored {
                disabled.disable(slot.id);
            }
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond disabling moves: it counts down at the end of the turn,
/// ends early if its move has no PP left, and says so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(16),
        sub_order: 2,
        run: Some(out_of_pp),
        unported: None,
    }),
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::Text("Encore".into())];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: true,
    visibility: Visibility::Log,
};

fn id() -> MoveId {
    MoveId::new(ID).expect("Encore is a move")
}

/// The move Encore would lock a Pokémon into, if it can: its last move, unless it's
/// marked `failencore`, or the Pokémon doesn't have it or has no PP left for it.
fn encorable(battle: &Battle<'_>, target: PokemonId) -> Option<MoveId> {
    let pokemon = battle.state.pokemon(target);
    let last = pokemon.last_move()?;
    if battle.patch.moves[last.as_str()]
        .flags
        .contains(&MoveFlag::Failencore)
    {
        return None;
    }
    let slot = pokemon.moves().iter().find(|slot| slot.id == last)?;
    (slot.pp > 0).then_some(last)
}

/// The move a Pokémon's Encore keeps it to, if it has one.
fn encored(battle: &Battle<'_>, pokemon: PokemonId) -> Option<MoveId> {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Encore>()
        .map(|encore| encore.move_id)
}

/// Replaces the target's move still to come this turn with one for the encored move, as
/// Champions' `onStart` does with Showdown's `changeAction`, unless it's the encored move
/// already or the target holds a Mental Herb that works. Recharging is left alone:
/// Showdown would replace it too, but having to recharge stops the new move the same way
/// before anything else can.
///
/// If the encored move does something of its own before the turn's moves, as Focus
/// Punch and Counter do, the new action brings that with it, to run once Encore's action
/// is over ([`run_charges`]).
///
/// # Errors
///
/// If the roll for Quick Claw can't be made.
fn change_action(
    battle: &mut Battle<'_>,
    target: PokemonId,
    encored: MoveId,
) -> Result<(), StepError> {
    let herb = ItemId::new("mentalherb").expect("an item");
    if battle.state.pokemon(target).item() == Some(herb) && !battle.ignoring_item(target) {
        return Ok(());
    }
    let Some(place) = battle
        .queue
        .iter()
        .position(|(action, _)| action.user == target)
    else {
        return Ok(());
    };
    let chosen = battle.queue[place].0.id;
    if chosen == Chosen::Move(encored) || chosen == Chosen::Recharge {
        return Ok(());
    }
    if super::events(encored).before_turn.is_some() || super::charge(encored).is_some() {
        battle.charges_to_come.push((target, encored));
    }
    let fraction = move_priority::fractional(battle, target, Chosen::Move(encored))?;
    // Showdown's `changeAction` picks a foe for the new action now, as it has no target.
    let mut changed = battle.queue[place].0;
    changed.id = Chosen::Move(encored);
    changed.target = None;
    let picked_from = crate::first_pick::foes_for(battle, &changed);
    let (action, old_fraction) = &mut battle.queue[place];
    action.id = Chosen::Move(encored);
    action.target = None;
    action.original_target = None;
    action.picked_from = picked_from;
    action.mega = false;
    action.moved_up = None;
    // A new action, as Showdown's `changeAction` makes, with no mark from Quash.
    action.quashed = false;
    *old_fraction = fraction;
    Ok(())
}

/// Which of the actions Encore brings with a move to run: Counter's and Mirror Coat's
/// (`beforeTurnMove`, order 5), or Focus Punch's and the like (`priorityChargeMove`,
/// order 107). White Herb's queued checks before 2026.6.17 (order 99) run between them
/// (`turn.rs`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Charges {
    /// Counter's and Mirror Coat's.
    BeforeTurn,
    /// Focus Punch's and the like.
    PriorityCharge,
}

/// Runs what the moves Encore changed to this action do before the turn's moves, of the
/// kind `which`, as Showdown's `changeAction` does: its `resolveAction` gives the new
/// move its `beforeTurnMove` or `priorityChargeMove` action as at the start of the turn,
/// and `insertChoice` puts them, with the move, at the front of the queue, since their
/// order comes before any move's. They run next, each followed by the check for waiting
/// effects, before the queue is sorted again for the next move (`before_turn.rs`,
/// `priority_charge.rs`).
///
/// # Errors
///
/// If a waiting effect needs something that isn't ported.
pub(crate) fn run_charges(battle: &mut Battle<'_>, which: Charges) -> Result<(), StepError> {
    let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut battle.charges_to_come)
        .into_iter()
        .partition(|&(_, id)| {
            (super::events(id).before_turn.is_some()) == (which == Charges::BeforeTurn)
        });
    battle.charges_to_come = later;
    for (user, id) in now {
        if let Some(hook) = super::events(id).before_turn {
            crate::before_turn::run_one(battle, user, id, hook)?;
        } else if let Some(charge) = super::charge(id) {
            let Some(at) = battle.state.position(user) else {
                continue;
            };
            battle.moment = Moment::After(at);
            crate::priority_charge::run(battle, user, charge)?;
        }
    }
    Ok(())
}

/// Ends the condition at the end of the turn if its holder has no PP left for its move,
/// as Showdown's `onResidual` for it.
#[allow(clippy::unnecessary_wraps, reason = "every handler has this signature")]
fn out_of_pp(battle: &mut Battle<'_>, bearer: Bearer) -> Result<(), StepError> {
    let Bearer::Pokemon(holder) = bearer else {
        return Ok(());
    };
    let Some(encored) = encored(battle, holder) else {
        return Ok(());
    };
    let has_pp = battle
        .state
        .pokemon(holder)
        .moves()
        .iter()
        .any(|slot| slot.id == encored && slot.pp > 0);
    if !has_pp {
        battle.end_condition(At::Volatile(holder, ID));
    }
    Ok(())
}

/// Encore's state: the move it keeps its holder to, which Showdown keeps as
/// `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Encore {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}
