//! What an attack does besides damage: changes to its user's stats, and what the code of
//! its `self` effect does to its user, as Burn Up's (Showdown's `selfDrops`), or its
//! having to recharge (`recharge.rs`), and its side effects on the target
//! (`secondaries`), in that order, after the damage and before anything reacts to the
//! hit.
//!
//! Each change to stats and side effect rolls a number from 100, even when it always
//! happens, as Showdown does; having to recharge doesn't roll. The roll is named after
//! what the effect does: `t1:p1a:shadowball:p2a:spd-down`,
//! `t1:p1a:ancientpower:self:all-up`, `t1:p1a:flamethrower:p2a:brn`, or `…:effect` for
//! anything else, such as Close Combat lowering two stats.
//!
//! A side effect can lower or raise stats, give a status (`set_status.rs`), make the
//! target flinch or confuse it (`conditions/confusion.rs`), start Heal Block
//! (`conditions/healblock.rs`) or a move's own condition, as Salt Cure's
//! (`moves/saltcure.rs`) or the one Sparkling Aria's code reads once it's done
//! (`moves/sparklingaria.rs`), or do what its own code does, as Tri Attack's
//! (`moves/triattack.rs`), which only the move's own side effect has. A status is tried
//! as Showdown's `trySetStatus` tries it (`set_status.rs`): a target that has a status
//! already, a type immune to it, the sun for freeze and Immunity for poison stop it, and
//! nothing is said. A flinch or confusion can be stopped by the target's effects, as
//! Inner Focus does (`status_guards.rs`).
//!
//! Before they're rolled, Showdown's `ModifySecondaries` event runs through the event
//! runner, in which Shield Dust keeps only the side effects on the user. Sheer Force
//! takes away both the side effects and the changes to the user's stats, unless the
//! move has no side effects (`effects/abilities/sheerforce.rs`). The user's effects can
//! add one after what's left of the move's own, as King's Rock and Stench add a chance to
//! flinch, even after Sheer Force: Showdown runs their `onModifyMove` after Sheer
//! Force's, so they add nothing to a move that lands without being used, as Future
//! Sight's hit (`moves/futuresight.rs`). Those the move's own `onPrepareHit` added come
//! last, as Fling's (`moves/fling.rs`).

use std::borrow::Cow;
use std::ops::ControlFlow;

use ps_data::{BoostsTable, HitEffect, Move, SecondaryEffect, StatusId};

use crate::battle::Battle;
use crate::conditions::{Flinch, Volatile, confusion, healblock};
use crate::damage::Hit;
use crate::effects;
use crate::event_runner;
use crate::moves;
use crate::moves::sparklingaria;
use crate::recharge;
use crate::trace::Bearer;
use crate::{
    BoostStat, Direction, Effect, Handler, Moment, Pick, Question, RollId, RollTarget, RollValue,
    StepError,
};

/// Changes to the attacker's own stats that come with the move, such as Draco Meteor's.
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn self_drops(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<(), StepError> {
    let Some(own) = &hit.usable.data.self_ else {
        return Ok(());
    };
    if effects::drops_side_effects(battle, hit.user, hit.usable.data) {
        return Ok(());
    }
    // Having to recharge, after Hyper Beam and the like, starts without a roll.
    if own.volatile_status.as_deref() == Some("mustrecharge") {
        recharge::start(battle, hit.user);
    }
    if let Some(boosts) = &own.boosts {
        let name = roll(
            battle,
            hit,
            RollTarget::User,
            question(Some(boosts), None, None),
        );
        if !battle
            .dice
            .chance(name, u32::from(own.chance.unwrap_or(100)), 100)?
        {
            return Ok(());
        }
        boost(battle, hit, true, boosts)?;
    }
    // Its own code comes after its stat changes, as Showdown's `runMoveEffects` runs it.
    if let Some(self_hit) = hit.usable.attack.and_then(|hooks| hooks.self_hit) {
        let effect = Effect::Move(hit.usable.id);
        battle.trace_handler(effect, Bearer::Pokemon(hit.user), Handler::Hit);
        self_hit(battle, hit.user)?;
    }
    Ok(())
}

/// The move's side effects on its target, each with its chance. When a substitute took
/// the hit, each still rolls, but only changes to the user's stats come of it, as
/// Showdown's `secondaries` does with no target.
///
/// # Errors
///
/// If a roll can't be made, or a side effect would start something that isn't ported.
pub(crate) fn secondaries(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    behind_substitute: bool,
) -> Result<(), StepError> {
    let data = hit.usable.data;
    let own: Vec<&SecondaryEffect> = if effects::drops_side_effects(battle, hit.user, data) {
        Vec::new()
    } else {
        data.secondaries
            .iter()
            .flatten()
            .chain(data.secondary.as_ref())
            .collect()
    };
    // The user's effects can add one, as King's Rock and Stench do (Showdown's
    // `ModifyMove`), each seeing what the one before added: with both, only the first
    // adds a flinch. A move that lands without being used, as Future Sight's hit, never
    // had a `ModifyMove`, so they add nothing to it.
    let mut added: Vec<SecondaryEffect> = Vec::new();
    let adders = if hit.usable.landing {
        Vec::new()
    } else {
        effects::of(battle, hit.user)
    };
    for (_, hooks) in adders {
        let Some(add) = hooks.added_secondary else {
            continue;
        };
        let so_far: Vec<&SecondaryEffect> = own.iter().copied().chain(&added).collect();
        if let Some(effect) = add(battle, hit.user, hit.usable, &so_far) {
            added.push(effect);
        }
    }
    // Then those the move's own `onPrepareHit` added, as Fling's: Showdown's
    // `ModifyMove` comes before it, and Sheer Force took nothing from them.
    let mut effects: Vec<&SecondaryEffect> = own
        .into_iter()
        .chain(&added)
        .chain(&hit.usable.added_secondaries)
        .collect();
    // Showdown asks only about a move that has side effects left.
    if !effects.is_empty() {
        modify_secondaries(battle, hit, behind_substitute, &mut effects)?;
    }
    for effect in effects {
        let own_code = is_own(data, effect);
        let name = if let Some(own) = &effect.self_ {
            let question = question(own.boosts.as_ref(), None, None);
            roll(battle, hit, RollTarget::User, question)
        } else {
            let question = question(
                effect.boosts.as_ref(),
                effect.status,
                effect.volatile_status.as_deref(),
            );
            let at = battle
                .state
                .position(hit.target)
                .expect("its target is on the field");
            roll(battle, hit, RollTarget::Position(at), question)
        };
        let chance = u32::from(effect.chance.unwrap_or(100));
        if battle.dice.chance(name, chance, 100)? {
            if behind_substitute {
                own_boosts(battle, hit, effect)?;
            } else {
                apply(battle, hit, effect, own_code)?;
            }
        }
    }
    Ok(())
}

/// What an effect does to an attack's side effects before they're rolled, as Shield Dust
/// takes away all but those on the user: called with the effect's holder, the hit and the
/// side effects left, which it may change. Showdown gives no `ModifySecondaries` handler
/// a priority, so every one has 0.
pub(crate) type ModifySecondaries =
    fn(&mut Battle<'_>, Bearer, &Hit<'_>, &mut Vec<&SecondaryEffect>) -> Result<(), StepError>;

/// Showdown's `ModifySecondaries` event, run by the event runner: the target's
/// `onModifySecondaries` ([`Hooks::modify_secondaries`](crate::effects::Hooks)), then the
/// user's `onSourceModifySecondaries`, by their holders' recorded speed. No effect in
/// Champions has an `onAlly…`, `onFoe…` or `onAny…` handler for it, nor does a side's or
/// the field's condition. Behind a substitute there's no target, so only the user's are
/// asked. Two of the same speed tie, as Shield Dust and its attacker's Parental Bond do,
/// and the tie is rolled, named after the hit: `t3:p1a:fakeout:p2a:secondaries-order`.
fn modify_secondaries(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    behind_substitute: bool,
    effects: &mut Vec<&SecondaryEffect>,
) -> Result<(), StepError> {
    let mut found = if behind_substitute {
        Vec::new()
    } else {
        event_runner::on_pokemon(battle, hit.target, Handler::ModifySecondaries, |hooks| {
            hooks.modify_secondaries.map(|hook| (0, hook))
        })
    };
    found.extend(event_runner::on_pokemon(
        battle,
        hit.user,
        Handler::SourceModifySecondaries,
        |hooks| hooks.source_modify_secondaries.map(|hook| (0, hook)),
    ));
    let name = hit.roll(battle, Question::SecondariesOrder);
    battle.run_event(name, found, |battle, handler| {
        (handler.hook)(battle, handler.holder, hit, effects)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// Whether `effect` is one of the move's own side effects, from its data, rather than
/// one an effect added, as King's Rock's flinch. In Showdown a side effect's code, as Tri
/// Attack's `onHit`, belongs to that side effect alone, and the move's hooks hold the
/// code of the one side effect its data has.
fn is_own(data: &Move, effect: &SecondaryEffect) -> bool {
    data.secondaries
        .iter()
        .flatten()
        .chain(data.secondary.as_ref())
        .any(|own| std::ptr::eq(own, effect))
}

/// What a side effect does once it happens, in Showdown's order: stats, status, a
/// condition, the code of the move's own side effect (`own_code`), then the user's
/// stats.
fn apply(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    effect: &SecondaryEffect,
    own_code: bool,
) -> Result<(), StepError> {
    if let Some(boosts) = &effect.boosts {
        boost(battle, hit, false, boosts)?;
    }
    if let Some(status) = effect.status {
        give_status(battle, hit, status)?;
    }
    match effect.volatile_status.as_deref() {
        Some("flinch") => {
            // As Showdown's `addVolatile`: not on a Pokémon with no HP left or that
            // flinched already, nor if an effect such as Inner Focus stops it, silently.
            // It lasts until the end of the turn.
            let target = battle.state.pokemon(hit.target);
            if target.hp() > 0
                && target.volatiles().get::<Flinch>().is_none()
                && battle
                    .volatile_refused(hit.target, "flinch", hit.user, Effect::Move(hit.usable.id))?
                    .is_none()
            {
                battle.start_volatile(hit.target, Volatile::Flinch(Flinch {}), Some(1));
            }
        }
        Some("confusion") => {
            confusion::try_start(battle, hit.target, hit.user, Effect::Move(hit.usable.id))?;
        }
        Some(healblock::ID) => healblock::start(battle, hit.target, hit.user, hit.usable.id)?,
        Some(sparklingaria::ID) => sparklingaria::start(battle, hit.target, hit.user)?,
        Some(moves::saltcure::ID) => moves::saltcure::start(battle, hit.target, hit.user)?,
        Some(moves::syrupbomb::ID) => moves::syrupbomb::start(battle, hit.target, hit.user)?,
        // Unreachable in Champions: the arms above cover every `volatileStatus` in the
        // side effects of ps-data's moves, for every patch.
        Some(other) => {
            return Err(StepError::Unported(Cow::Owned(format!(
                "a side effect's {other}"
            ))));
        }
        None => {}
    }
    // Code of the side effect's own, as Tri Attack's, comes after what its data does.
    // ps-data leaves the code out, so the move's hooks say it's there. Behind a
    // substitute it doesn't run, so Tri Attack picks no status, nor for a side effect
    // the move didn't have, as King's Rock's flinch.
    if let Some(code) = hit
        .usable
        .attack
        .and_then(|hooks| hooks.side_effect)
        .filter(|_| own_code)
    {
        let effect = Effect::Move(hit.usable.id);
        battle.trace_handler(effect, Bearer::Pokemon(hit.user), Handler::Hit);
        code(battle, hit)?;
    }
    own_boosts(battle, hit, effect)
}

/// What a side effect does to its user's stats, which it does even when a substitute
/// took the hit, as Flame Charge's Speed.
fn own_boosts(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    effect: &SecondaryEffect,
) -> Result<(), StepError> {
    if let Some(HitEffect {
        boosts: Some(boosts),
        ..
    }) = &effect.self_
    {
        boost(battle, hit, true, boosts)?;
    }
    Ok(())
}

/// Gives the target a status from a side effect, as Showdown's `trySetStatus`: nothing
/// is said if it can't have it.
///
/// # Errors
///
/// If something that would stop it is unported, or a roll can't be made.
pub(crate) fn give_status(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    status: StatusId,
) -> Result<(), StepError> {
    battle.try_set_status(hit.target, status, hit.user, Effect::Move(hit.usable.id))?;
    Ok(())
}

/// Gives the target one of `statuses`, picked at random, as the side effects of Tri
/// Attack and Dire Claw do: the pick is named after the hit (`t1:p1a:triattack:p2a:status`),
/// and the status is tried as the side effect's own code tries it, so that sleep doesn't
/// name the move (`set_status.rs`).
///
/// # Errors
///
/// If the pick can't be made, or something that would stop the status is unported.
pub(crate) fn give_random_status(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    statuses: [StatusId; 3],
) -> Result<(), StepError> {
    let status = random_status(battle, hit, statuses)?;
    let effect = Effect::Move(hit.usable.id);
    battle.try_set_status_by_code(hit.target, status, hit.user, effect)?;
    Ok(())
}

/// Picks one of `statuses` at random for the hit's side effect, named after the hit
/// (`t1:p1a:triattack:p2a:status`), as Showdown's `sample`.
///
/// # Errors
///
/// If the pick can't be made.
pub(crate) fn random_status(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    statuses: [StatusId; 3],
) -> Result<StatusId, StepError> {
    let list = statuses.map(|status| RollValue::Pick(Pick::Status(status)));
    let name = hit.roll(battle, Question::Status);
    let RollValue::Pick(Pick::Status(status)) = battle.dice.sample(name, &list)? else {
        unreachable!("only statuses are listed");
    };
    Ok(status)
}

/// Changes the user's stats, or the target's, as a side effect: nothing is said of a
/// stat that can't go any further.
fn boost(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    own: bool,
    table: &BoostsTable,
) -> Result<(), StepError> {
    let changes = moves::changes(table, hit.usable.id.as_str());
    let who = if own { hit.user } else { hit.target };
    battle.boost(
        who,
        &changes,
        Some(hit.user),
        Effect::Move(hit.usable.id),
        true,
    )?;
    Ok(())
}

/// What a side effect's roll decides, by what the effect does.
fn question(
    boosts: Option<&BoostsTable>,
    status: Option<StatusId>,
    volatile: Option<&str>,
) -> Question {
    if let Some(status) = status {
        return match status {
            StatusId::Brn => Question::Burn,
            StatusId::Psn => Question::Poison,
            StatusId::Tox => Question::Toxic,
            StatusId::Par => Question::Paralysis,
            StatusId::Frz => Question::Freeze,
            StatusId::Slp => Question::SideEffect,
        };
    }
    match volatile {
        Some("flinch") => return Question::Flinch,
        Some("confusion") => return Question::Confusion,
        Some(_) => return Question::SideEffect,
        None => {}
    }
    let Some(table) = boosts else {
        return Question::SideEffect;
    };
    let changes = moves::changes(table, "");
    match changes.as_slice() {
        [(stat, change)] => {
            let direction = if *change > 0 {
                Direction::Up
            } else {
                Direction::Down
            };
            Question::Boost(*stat, direction)
        }
        all if all.len() == 5
            && all.iter().all(|(stat, change)| {
                *change > 0 && !matches!(stat, BoostStat::Accuracy | BoostStat::Evasion)
            }) =>
        {
            Question::AllUp
        }
        _ => Question::SideEffect,
    }
}

/// The name of a side effect's roll.
fn roll(battle: &Battle<'_>, hit: &Hit<'_>, target: RollTarget, question: Question) -> RollId {
    let mut moment = hit.moment;
    moment.target = Some(target);
    RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(moment),
        occurrence: hit.occurrence,
        question,
    }
}
