//! A Pokémon using a move: Showdown's `runMove`, `useMove` and the steps of a hit, for
//! the moves the engine can use (`moves.rs`).
//!
//! In order: the move action is counted (Showdown's `activeMoveActions`, which Fake Out
//! reads), then its targets are found (`targets.rs`), or for some moves only once nothing
//! has stopped them and PP is taken (`targets::aimed_late`). Showdown picks a foe again
//! for such a move as it starts, before anything can stop it, if the one picked as the
//! choice was made has fainted or left. A move stopped after that, by sleep, a flinch or
//! having no PP left, isn't aimed: neither pick changes anything, so the engine makes
//! neither. Showdown's `BeforeMove` runs (`move_checks.rs`): Chilly Reception's joke is
//! told, then sleep, a flinch, Throat Chop, a foe's Imprison, confusion or paralysis may
//! stop the move, and then the `MoveAborted` event runs (`move_aborted.rs`). The move's
//! own last check may stop it next, as Focus Punch's does when its user lost focus. PP is
//! taken, or the move can't be used if there's none left, and more for a foe's Pressure
//! once the log says the move was used (`pp.rs`). The move becomes its user's last move,
//! noting where it was aimed (`last_move.rs`). The move's own `onTryMove` may stop it, as
//! a two-turn move does as it charges (`two_turn.rs`). Then Showdown's `TryMove` event
//! runs (`try_move.rs`): Damp may stop it, and if not, Metronome's condition counts it.
//! The move's own checks that it can be used come next, as Rest's and Protect's
//! (`move_checks.rs`), or what it does instead of hitting, as Future Sight sets up its
//! attack to land later (`moves/futuresight.rs`). Then the steps that decide which
//! targets it reaches run (`hit_steps.rs`), unless it's aimed at the whole field or a
//! side, which it always reaches, as Showdown's `tryMoveHit`, and it hits them
//! (`reach.rs`). How the move went is kept as it gets as far as it will
//! (`move_result.rs`). An attack hits its targets (`attack.rs`), or a status move acts on
//! them (`status_move.rs`): it changes stats, heals, gives a status, or does what its
//! code does instead; Showdown writes `-fail` for one only where something said it
//! failed: healing at full HP, a status that can't start (`set_status.rs`), forcing a
//! switch with no one to bring in, or its code. A move such as Roar marks its target to
//! be forced out (`drag.rs`). Stats that can't go any further say so on their own lines.
//! Last, the `AfterMove` event runs (`after_move.rs`).
//!
//! An attack such as Explosion makes its user faint just after the log says it was used,
//! before anything is hit.
//!
//! A move with nobody to hit, as one aimed only at an ally in singles or at a partner
//! that has fainted, is marked `[notarget]` and fails, after its PP is taken. Its `move`
//! line names whom it was aimed at, or `null` for nobody. A move that lands in a later
//! turn, as Future Sight does, keeps a target that has fainted (`targets.rs`).
//!
//! A move can be aimed at a Pokémon revived in its slot that waits there to switch back
//! in (`Battle::inactive_in_slot`): it has HP, so nothing aims the move elsewhere, and
//! it's named without its position, as off the field. The move goes through every step
//! of a hit against it, accuracy included, but it isn't active, so an attack works out
//! its damage without hurting it (`hit_damages.rs`), and a status move can't change its
//! stats, heal it or give it a status (`status_move.rs`). A move such as Roar forces it
//! out (`drag.rs`).
//!
//! A move that fails or misses changes the `move` line already written: Showdown adds
//! `[still]` or `[miss]` to it, and `[still]` hides its target. A spread move adds
//! `[spread]` and the positions it hit.
//!
//! A move used from inside another, as Sleep Talk uses one, goes through the same steps
//! from its `ModifyMove` on ([`use_inner`], `called_move.rs`). Its `move` line ends
//! `[from]` the move that called it, as does that of a move another moved up, as Round
//! does its partner's (`prioritized.rs`); a locked move's ends `[from] lockedmove`. A
//! move Magic Bounce sends back goes through the same steps (`bounced_move.rs`).
//! `ModifyMove` may stop a called move before its `move` line (`modify_move.rs`).
//!
//! Rolls during a move are named after its user's position, the move, and how many
//! times that position has used it this turn: `t1:p2a:spite:p1a:accuracy`.

use ps_data::MoveFlag;
use serde::{Deserialize, Serialize};

use crate::after_move;
use crate::battle::Battle;
use crate::bounced_move;
use crate::conditions::choicelock;
use crate::first_pick::{self, FoesAtChoice};
use crate::last_move;
use crate::modify_move;
use crate::move_aborted;
use crate::move_checks;
use crate::move_drawing;
use crate::move_result;
use crate::moves::{self, Usable};
use crate::options;
use crate::pp;
use crate::prioritized::MovedUp;
use crate::reach;
use crate::recharge;
use crate::spread_target;
use crate::swap_position;
use crate::targets;
use crate::trace::Bearer;
use crate::try_move;
use crate::{
    Arg, ConditionId, Effect, EffectMoment, Handler, HpInfo, LineKind, Moment, MoveId, MoveResult,
    MoveTarget, PokemonId, Position, Question, RollId, Stage, StepError, Tag,
};

/// A move chosen for this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MoveAction {
    pub user: PokemonId,
    pub id: Chosen,
    /// The position it's aimed at, for moves that need one chosen.
    pub target: Option<Position>,
    /// Its user Mega Evolves first (`mega.rs`).
    pub mega: bool,
    /// The move that moved it to the front of the turn's queue, as Round does its
    /// partner's (`prioritized.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_up: Option<MovedUp>,
    /// Quash sent it to the back of the turn's queue (`quashed.rs`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quashed: bool,
    /// The Pokémon that was at `target` when the move was chosen, Showdown's
    /// `originalTarget`, noted as the turn's choices are made (`turn.rs`), or as a move
    /// adds an action (`moves/instruct.rs`). A move that keeps its target goes to it, if
    /// it's still on the field, even after a swap, as Ally Switch makes
    /// (`swap_position.rs`). One aimed at random, as Outrage is, picks a foe at random if
    /// it isn't (`targets.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_target: Option<PokemonId>,
    /// The foes its target could be picked from as the choice was made, for a move with
    /// no target chosen whose foe Showdown picks then (`first_pick.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picked_from: Option<FoesAtChoice>,
    /// A move added it as it hit, as Instruct does (`moves/instruct.rs`), rather than its
    /// user choosing it as the turn began. Showdown's `resolveAction` resolves such an
    /// action only then, which decides how Curse is aimed (`moves/curse.rs`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub added: bool,
}

/// What a Pokémon chose to use: a move, or Recharge, which Showdown chooses like a move
/// but isn't one (`recharge.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Chosen {
    Move(MoveId),
    Recharge,
}

/// Uses a move, if its user is still on the field.
pub(crate) fn run(battle: &mut Battle<'_>, action: MoveAction) -> Result<(), StepError> {
    let user = action.user;
    let Some(position) = battle.state.position(user) else {
        return Ok(());
    };
    if battle.state.pokemon(user).hp() == 0 {
        return Ok(());
    }
    // Showdown's `runMove` counts the action before anything can stop the move, and
    // runs Recharge as a move too.
    let actions = battle.state.pokemon(user).active_move_actions();
    battle.write_active_move_actions(user, actions.saturating_add(1));
    let id = match action.id {
        Chosen::Move(id) => id,
        Chosen::Recharge => {
            // Showdown's `mustrecharge` stops the move with `null`, which isn't a failure.
            move_result::finish(battle, user, MoveResult::Skipped);
            return recharge::run(battle, user);
        }
    };
    let mut usable = moves::usable(battle, id)?;
    move_result::begin(battle, user);
    // Showdown's active move, which Mold Breaker makes ignore others' abilities until
    // the action ends (`turn.rs` clears it).
    battle.start_active_move(user, id);
    let name = Effect::Move(id).name();
    let next_use = battle.next_use(position, name);
    let chosen = swap_position::chosen_target(battle, user, id, &action);
    let original = action.original_target;
    // Most moves are aimed now; some only once they're sure to be used.
    let late = targets::aimed_late(battle, user, id, chosen);
    let aimed = (!late)
        .then(|| targets::aim(battle, user, id, chosen, original, action.added, next_use))
        .transpose()?;
    if move_checks::stopped_before(battle, user, position, id)? {
        move_aborted::run(battle, user, position, id)?;
        // Showdown clears the active move as failed, so it isn't the battle's last move
        // (`last_move.rs`).
        battle.clear_active_move();
        return Ok(());
    }
    // The move's own last check, as Focus Punch's: it fails, with no `MoveAborted`.
    if moves::stopped_by_own_check(battle, user, id) {
        battle.clear_active_move();
        return Ok(());
    }

    // A locked move, such as the strike of a two-turn move, costs no PP, even for
    // Pressure (`options.rs`). `twoturnmove` stays until the end of the turn, so a
    // second move by the same Pokémon this turn would count as locked too. Instruct
    // can't give it one, as it refuses two-turn moves, and Dancer isn't ported.
    let locked = options::locked_move(&battle.state, user).is_some();
    // A move that can't be used twice in a row, as Gigaton Hammer, used again anyway, as
    // through Instruct, gets a hint once it's done.
    let again = battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Cantusetwice)
        && battle.state.pokemon(user).last_move() == Some(id);
    if !locked && !pp::take(battle, user, id) {
        battle.clear_active_move();
        return Ok(());
    }
    let (aim, picked) = match aimed {
        Some(aim) => (aim, None),
        None => first_pick::aim_late(battle, &action, id, chosen, next_use)?,
    };
    last_move::used(battle, user, id, action.target.or(picked), &aim);
    choicelock::lock(battle, user, id);
    // An action another move moved up, as Round does its partner's, comes from that
    // move, unless the move is locked (`prioritized.rs`).
    if let Some(moved_up) = action.moved_up.filter(|_| !locked) {
        usable.source = moved_up.by;
        battle.inherit_ignored_abilities(moved_up.ignores_abilities);
    }
    // Showdown's `runMove` passes the target it picked first to the `AfterMove` event,
    // before the move is aimed again or drawn.
    let first_target = aim.shown;
    let (usable, occurrence) = use_inner(battle, usable, user, position, aim, locked)?;
    let after = stage_name(battle, position, name, occurrence, Stage::AfterMove);
    // The `AfterMove` event is about the move used last, Showdown's active move, which
    // is one used from inside this one, as by Sleep Talk, if there was one
    // (`called_move.rs`).
    let usable = battle.used_inside.take().unwrap_or(usable);
    after_move::run(battle, after, user, first_target, &usable)?;
    if again && usable.id == id && battle.state.position(user).is_some() {
        let hint = format!(
            "Some effects can force a Pokemon to use {} again in a row.",
            usable.data.name
        );
        battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    }
    battle.resolve_move_faints()?;
    Ok(())
}

/// Uses a move once it's sure to be used, from its `ModifyMove` to its hits: Showdown's
/// `useMoveInner` from there on, which a move used from inside another goes through too
/// (`called_move.rs`). `aim` is whom it's aimed at, and `locked` whether it's a locked
/// move, as a two-turn move's strike is. Gives the move as it ended up, and which use of
/// it this is in the turn.
pub(crate) fn use_inner(
    battle: &mut Battle<'_>,
    mut usable: Usable,
    user: PokemonId,
    position: Position,
    mut aim: targets::Aim,
    locked: bool,
) -> Result<(Usable, u8), StepError> {
    let id = usable.id;
    let name = Effect::Move(id).name();
    let occurrence = battle.count_use(position, name);
    let try_move_name = stage_name(battle, position, name, occurrence, Stage::TryMove);
    let goes_on = modify_move::run(battle, &mut usable, user, aim.targets.first().copied())?;
    // Showdown keeps the move before anything can stop it, and reads the type its
    // `ModifyType` gave it.
    last_move::set_out(battle, user, &usable);
    if !goes_on {
        return Ok((usable, occurrence));
    }
    // A move its own `onModifyMove` made a spread move, or a move aimed at random, is
    // aimed again.
    if usable.target != usable.data.target && targets::spread(usable.target) {
        aim = spread_target::aim_again(battle, user, id, usable.target, occurrence)?;
    } else if usable.target != usable.data.target && usable.target == MoveTarget::RandomNormal {
        aim = targets::aim_again_at_random(battle, user, id, occurrence)?;
    }
    // Lightning Rod and Storm Drain draw a move by its type, which `ModifyType` may have
    // just changed.
    move_drawing::draw(battle, user, &usable, &mut aim)?;
    write_move_line(battle, user, &usable, &aim, locked);
    say_drawn(battle, &aim);
    if !locked {
        pp::pressure(battle, &usable, user, &aim.targets)?;
    }
    // With somebody to aim at, even if there's nobody to hit, the move's own `onTryMove`
    // may stop it, as a two-turn move's charging does, then Damp may, and Explosion and
    // the like make their user faint before anything is hit.
    let stopped = stopped_on_try(battle, &mut usable, user, &aim, try_move_name)?;
    if let Some(result) = stopped {
        move_result::finish(battle, user, result);
        moves::steelbeam::stopped(battle);
    }
    let goes_on = stopped.is_none();
    if goes_on && aim.shown.is_some() {
        battle.self_destruct(&usable, user);
    }
    if goes_on && aim.targets.is_empty() {
        battle.attr_last_move(Tag::NoTarget, None)?;
        battle.add_fail(user);
    }
    // A move with no target ends here, as does one that's stopped or fails its own check.
    if !goes_on || !move_checks::passes_own_check(battle, &usable, user, &aim.targets)? {
        return Ok((usable, occurrence));
    }

    // A move such as Future Sight does something else instead of hitting, and has
    // worked unless it failed doing it.
    if let Some(instead) = usable.attack.and_then(|hooks| hooks.instead) {
        act_instead(battle, instead, user, id, aim.targets[0])?;
        return Ok((usable, occurrence));
    }

    reach::run(battle, &mut usable, user, position, &aim, occurrence)?;
    Ok((usable, occurrence))
}

/// Runs what a move does instead of hitting (`AttackHooks::instead`), as its `onTry`: the
/// move worked unless it failed doing it.
fn act_instead(
    battle: &mut Battle<'_>,
    instead: moves::Instead,
    user: PokemonId,
    id: MoveId,
    target: PokemonId,
) -> Result<(), StepError> {
    battle.trace_handler(Effect::Move(id), Bearer::Pokemon(user), Handler::Try);
    let refusal = instead(battle, user, target);
    let worked = move_checks::passes(battle, user, refusal)?;
    let result = if worked {
        MoveResult::Worked
    } else {
        MoveResult::Failed
    };
    move_result::finish(battle, user, result);
    Ok(())
}

/// How the move went if its own `onTryMove` or the checks that follow it stop it, if it
/// has somebody to aim at, or `None` if it goes on. The move's own says how, as a
/// two-turn move charging is skipped, Showdown's `null`; anything else stopping it
/// fails.
fn stopped_on_try(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    aim: &targets::Aim,
    try_move_name: RollId,
) -> Result<Option<MoveResult>, StepError> {
    if aim.shown.is_none() {
        return Ok(None);
    }
    // Showdown's `target` once the targets are known is the last of them.
    let aimed_at = aim.targets.last().copied().or(aim.shown);
    // The move's own `onTryMove` runs alone first, as Showdown's `singleEvent`.
    if let Some(try_move) = usable.attack.and_then(|hooks| hooks.try_move) {
        let id = usable.id;
        let stopped = battle.run_single_event(
            Effect::Move(id),
            Bearer::Pokemon(user),
            Handler::TryMove,
            |battle| try_move(battle, user, usable, aimed_at),
        )?;
        if stopped.is_some() {
            return Ok(stopped);
        }
    }
    let goes_on = try_move::run(battle, user, aimed_at, usable, try_move_name)?;
    Ok((!goes_on).then_some(MoveResult::Failed))
}

/// The name of a tie between effects at a stage of the move: as it's about to be used,
/// or once it's done.
pub(crate) fn stage_name(
    battle: &Battle<'_>,
    position: Position,
    name: crate::EffectName,
    occurrence: u8,
    stage: Stage,
) -> RollId {
    RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: name,
            target: None,
            hit: None,
            stage: Some(stage),
        }),
        occurrence,
        question: Question::EffectOrder,
    }
}

/// Writes the `move` line, naming whom the move is aimed at, or `null` for nobody. A
/// locked move's ends `[from] lockedmove`, and one used from inside another, or moved up
/// by another, ends `[from]` that move, as `[from] move: Sleep Talk`; one Magic Bounce
/// sent back ends `[from] ability: Magic Bounce`.
fn write_move_line(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &Usable,
    aim: &targets::Aim,
    locked: bool,
) {
    let shown = aim
        .shown
        .map_or(Arg::Text("null".into()), |shown| battle.pokemon_arg(shown));
    let mut args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(usable.id)),
        shown,
    ];
    if locked {
        let from = Effect::Condition(ConditionId::new("lockedmove").expect("a condition"));
        args.push(Arg::from_effect(from));
    } else if let Some(source) = usable.source {
        args.push(Arg::from_effect(Effect::Move(source)));
    } else if usable.bounced.is_some() {
        args.push(Arg::from_effect(bounced_move::by()));
    }
    battle.add_move_line(args);
}

/// Says which Pokémon's ability drew the move to it, as Lightning Rod does, once the
/// `move` line names it (`targets.rs`).
fn say_drawn(battle: &mut Battle<'_>, aim: &targets::Aim) {
    if let Some((holder, ability)) = aim.drawn_by {
        battle.add_activate(holder, Arg::Effect(Effect::Ability(ability)));
    }
}

impl Battle<'_> {
    /// A Pokémon's HP and status now, for the log.
    pub(crate) fn hp_info(&self, id: PokemonId) -> HpInfo {
        let pokemon = self.state.pokemon(id);
        HpInfo {
            hp: pokemon.hp(),
            max_hp: pokemon.stats().hp,
            status: pokemon.status(),
        }
    }
}
