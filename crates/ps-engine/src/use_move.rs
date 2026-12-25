//! A Pokémon using a move: Showdown's `runMove`, `useMove` and the steps of a hit, for
//! the moves the engine can use (`moves.rs`).
//!
//! In order: the move action is counted (Showdown's `activeMoveActions`, which Fake Out
//! reads), then its targets are found (`targets.rs`). Showdown's `BeforeMove` runs
//! (`move_checks.rs`): Chilly Reception's joke is told, then sleep, a flinch, Throat
//! Chop, a foe's Imprison, confusion or paralysis may stop the move, and then the
//! `MoveAborted` event runs (`move_aborted.rs`). PP is taken, or the move can't be used
//! if there's none left, and more for a foe's Pressure once the log says the move was
//! used (`pp.rs`). The move's own `onTryMove` may stop it, as a two-turn move does as it
//! charges (`two_turn.rs`). Then Showdown's `TryMove` event runs (`try_move.rs`): Damp
//! may stop it, and if not, Metronome's condition counts it. The move's own checks that
//! it can be used come next, as Rest's and Protect's (`move_checks.rs`), or what it does
//! instead of hitting, as Future Sight sets up its attack to land later
//! (`moves/futuresight.rs`). Then the steps that decide which targets it reaches run
//! (`hit_steps.rs`), unless it's aimed at the whole field or a
//! side, which it always reaches, as Showdown's `tryMoveHit`; the move counts as having
//! worked if it reaches one (`move_result.rs`). Then an attack hits them (`attack.rs`),
//! or a status move acts on them (`status_move.rs`): it changes stats, heals, gives a
//! status, or does what its code does instead; Showdown writes `-fail` for one only
//! where something said it failed: healing at full HP, a status that can't start
//! (`set_status.rs`), forcing a switch with no one to bring in, or its code. A move
//! such as Roar marks its target to be forced out (`drag.rs`). Stats that can't go any
//! further say so on their own lines. Last, the `AfterMove` event runs (`after_move.rs`).
//!
//! An attack such as Explosion makes its user faint just after the log says it was used,
//! before anything is hit.
//!
//! A move with nobody to hit, as one aimed only at an ally in singles or at a partner
//! that has fainted, is marked `[notarget]` and fails, after its PP is taken. Its `move`
//! line names whom it was aimed at, or `null` for nobody.
//!
//! A move that fails or misses changes the `move` line already written: Showdown adds
//! `[still]` or `[miss]` to it, and `[still]` hides its target. A spread move adds
//! `[spread]` and the positions it hit.
//!
//! Rolls during a move are named after its user's position, the move, and how many
//! times that position has used it this turn: `t1:p2a:spite:p1a:accuracy`.

use ps_data::MoveCategory;
use serde::{Deserialize, Serialize};

use crate::after_move;
use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::conditions::{ChoiceLock, Volatile};
use crate::hit_steps;
use crate::modify_move;
use crate::move_aborted;
use crate::move_checks;
use crate::move_drawing;
use crate::move_result;
use crate::moves::{self, Usable};
use crate::options;
use crate::pp;
use crate::prepare_hit;
use crate::recharge;
use crate::scripted_target;
use crate::status_move;
use crate::targets;
use crate::trace::Bearer;
use crate::try_move;
use crate::{
    Arg, ConditionId, Effect, EffectMoment, Handler, HpInfo, Moment, MoveId, PokemonId, Position,
    Question, RollId, Stage, StepError, Tag,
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
        Chosen::Recharge => return recharge::run(battle, user),
    };
    let mut usable = moves::usable(battle, id)?;
    move_result::begin(battle, user);
    // Showdown's active move, which Mold Breaker makes ignore others' abilities until
    // the action ends (`turn.rs` clears it).
    battle.start_active_move(user, id);
    let name = Effect::Move(id).name();
    let next_use = battle.next_use(position, name);
    // Most moves are aimed now; one aimed its own way only once it's sure to be used.
    let late = scripted_target::aimed_late(battle, user, id);
    let aimed = (!late)
        .then(|| targets::aim(battle, user, id, action.target, next_use))
        .transpose()?;
    if move_checks::stopped_before(battle, user, position, id)? {
        move_aborted::run(battle, user, position, id)?;
        return Ok(());
    }
    let mut aim = aimed.map_or_else(
        || targets::aim(battle, user, id, action.target, next_use),
        Ok,
    )?;

    // A locked move, such as the strike of a two-turn move, costs no PP, even for
    // Pressure (`options.rs`). `twoturnmove` stays until the end of the turn, so a
    // second move by the same Pokémon this turn would count as locked too; nothing
    // ported, such as Dancer or Instruct, can give it one.
    let locked = options::locked_move(&battle.state, user).is_some();
    if !locked && !pp::take(battle, user, id) {
        return Ok(());
    }
    battle.write_last_move(user, Some(id));
    lock_choice(battle, user, id);
    let occurrence = battle.count_use(position, name);
    let after = stage_name(battle, position, name, occurrence, Stage::AfterMove);
    let try_move_name = stage_name(battle, position, name, occurrence, Stage::TryMove);
    modify_move::run(battle, &mut usable, user)?;
    // Lightning Rod and Storm Drain draw a move by its type, which `ModifyType` may have
    // just changed.
    move_drawing::draw(battle, user, id, usable.kind, &mut aim);
    write_move_line(battle, user, id, &aim, locked);
    say_drawn(battle, &aim);
    if !locked {
        pp::pressure(battle, &usable, user, &aim.targets)?;
    }
    // With somebody to aim at, even if there's nobody to hit, the move's own `onTryMove`
    // may stop it, as a two-turn move's charging does, then Damp may, and Explosion and
    // the like make their user faint before anything is hit.
    let goes_on = goes_on(battle, &usable, user, &aim, action.target, try_move_name)?;
    if goes_on && aim.shown.is_some() {
        battle.self_destruct(&usable, user);
    }
    if goes_on && aim.targets.is_empty() {
        battle.attr_last_move(Tag::NoTarget, None)?;
        battle.add_fail(user);
    }
    // A move with no target ends here, as does one that's stopped or fails its own check.
    if !goes_on || aim.targets.is_empty() || !move_checks::passes_own_check(battle, &usable, user)?
    {
        after_move::run(battle, after, user, &usable)?;
        battle.resolve_move_faints();
        return Ok(());
    }

    // A move such as Future Sight does something else instead of hitting, and has
    // worked unless it failed doing it.
    if let Some(instead) = usable.attack.and_then(|hooks| hooks.instead) {
        act_instead(battle, instead, user, id, aim.targets[0])?;
        after_move::run(battle, after, user, &usable)?;
        battle.resolve_move_faints();
        return Ok(());
    }

    let Reach {
        prepared,
        reached,
        spread,
        smart,
    } = reach(battle, &mut usable, user, position, &aim, occurrence)?;
    move_result::finish(battle, user, !reached.is_empty());
    if usable.data.category == MoveCategory::Status {
        status_move::run(
            battle, &usable, user, position, &reached, spread, occurrence,
        )?;
        if spread && prepared {
            attack::mark_spread(battle, &reached)?;
        }
        if !reached.is_empty() {
            battle.resolve_hit_faints(user);
        }
    } else {
        let attack = Attack {
            usable: &usable,
            user,
            position,
            targets: reached,
            // Showdown's `target` once the targets are known is the last of them. With
            // none, the attack reaches nobody, and it isn't used.
            aimed_at: aim.targets.last().copied().or(aim.shown).unwrap_or(user),
            spread,
            smart,
            occurrence,
        };
        attack::run(battle, &attack)?;
    }

    after_move::run(battle, after, user, &usable)?;
    battle.resolve_move_faints();
    Ok(())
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
    move_result::finish(battle, user, worked);
    Ok(())
}

/// Whether the move goes on past its own `onTryMove` and the checks that follow it, if it
/// has somebody to aim at.
fn goes_on(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    aim: &targets::Aim,
    target: Option<Position>,
    try_move_name: RollId,
) -> Result<bool, StepError> {
    if aim.shown.is_none() {
        return Ok(true);
    }
    // The move's own `onTryMove` runs alone first, as Showdown's `singleEvent`.
    if let Some(try_move) = usable.attack.and_then(|hooks| hooks.try_move) {
        let id = usable.id;
        let goes_on = battle.run_single_event(
            Effect::Move(id),
            Bearer::Pokemon(user),
            Handler::TryMove,
            |battle| try_move(battle, user, id, target),
        )?;
        if !goes_on {
            return Ok(false);
        }
    }
    try_move::run(battle, user, usable, try_move_name)
}

/// Whom a move reaches of those it's aimed at, and how it hits them.
struct Reach {
    /// Whether the move got ready to hit, as Showdown's `PrepareHit`.
    prepared: bool,
    reached: Vec<PokemonId>,
    /// Whether it's a spread move, which Showdown decides before any target is checked.
    spread: bool,
    /// Whether it hits each target once, as Dragon Darts can (`smart_target.rs`).
    smart: bool,
}

/// Whom a move reaches, once it's ready to hit: everyone it's aimed at for a move aimed
/// at the field or a side, otherwise those that pass the steps of a hit
/// (`hit_steps.rs`).
fn reach(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    position: Position,
    aim: &targets::Aim,
    occurrence: u8,
) -> Result<Reach, StepError> {
    // Dragon Darts aimed at two isn't a spread move.
    let spread = aim.targets.len() > 1 && !aim.smart;
    let mut smart = aim.smart;
    let name = Effect::Move(usable.id).name();
    let accuracy = |battle: &Battle<'_>, target| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(attack::moment(battle, position, name, user, target, None)),
        occurrence,
        question: Question::Accuracy,
    };
    let prepared = prepare_hit::run(battle, usable, user, spread, occurrence)?;
    let reached = if !prepared {
        Vec::new()
    } else if targets::at_field_or_side(usable.data.target) {
        aim.targets.clone()
    } else {
        let targets = &aim.targets;
        hit_steps::reached(battle, usable, user, targets, spread, &mut smart, accuracy)?
    };
    Ok(Reach {
        prepared,
        reached,
        spread,
        smart,
    })
}

/// The name of a tie between effects at a stage of the move: as it's about to be used,
/// or once it's done.
fn stage_name(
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

/// A Choice item locks its holder into the move it uses, as Showdown's `onModifyMove`
/// for it, unless it's locked already. The lock keeps the move (`conditions/choicelock.rs`).
fn lock_choice(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) {
    let choice = battle
        .state
        .pokemon(user)
        .item()
        .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
    if choice
        && battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<ChoiceLock>()
            .is_none()
    {
        let lock = Volatile::ChoiceLock(ChoiceLock { move_id: id });
        battle.start_volatile(user, lock, None);
    }
}

/// Writes the `move` line, naming whom the move is aimed at, or `null` for nobody. A
/// locked move's ends `[from] lockedmove`.
fn write_move_line(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    aim: &targets::Aim,
    locked: bool,
) {
    let shown = aim
        .shown
        .map_or(Arg::Text("null".into()), |shown| battle.pokemon_arg(shown));
    let mut args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(id)),
        shown,
    ];
    if locked {
        let from = Effect::Condition(ConditionId::new("lockedmove").expect("a condition"));
        args.push(Arg::from_effect(from));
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
