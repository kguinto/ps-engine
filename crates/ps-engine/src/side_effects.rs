//! What an attack does besides damage: changes to its user's stats (Showdown's
//! `selfDrops`), or its having to recharge (`recharge.rs`), and its side effects on the
//! target (`secondaries`), in that order, after the damage and before anything reacts to
//! the hit.
//!
//! Each change to stats and side effect rolls a number from 100, even when it always
//! happens, as Showdown does; having to recharge doesn't roll. The
//! roll is named after what the effect does: `t1:p1a:shadowball:p2a:spd-down`,
//! `t1:p1a:ancientpower:self:all-up`, `t1:p1a:flamethrower:p2a:brn`, or
//! `…:effect` for anything else, such as Close Combat lowering two stats.
//!
//! A side effect can lower or raise stats, give a status, make the target flinch or
//! confuse it, or do what its own code does, as Tri Attack's (`moves/triattack.rs`).
//! Safeguard silently stops a status from a foe (`moves/safeguard.rs`). Of the statuses
//! only paralysis is ported, and confusion isn't, so if
//! another would start, the battle stops. A status can't start on a Pokémon whose type is
//! immune to it, or freeze one in the sun, or poison one with Immunity, and that's
//! checked first.
//! Shield Dust keeps only the side effects on the user. Sheer Force takes away both the
//! side effects and the changes to the user's stats, unless the move has no side effects
//! (`effects/abilities/sheerforce.rs`). The user's effects can add one after what's left
//! of the move's own, as King's Rock adds a chance to flinch, even after Sheer Force:
//! Showdown runs King's Rock's `onModifyMove` after Sheer Force's.

use std::borrow::Cow;

use ps_data::{BoostsTable, HitEffect, SecondaryEffect, StatusId};

use crate::battle::Battle;
use crate::conditions::Weather;
use crate::conditions::{Flinch, Volatile};
use crate::damage::Hit;
use crate::effects;
use crate::moves;
use crate::recharge;
use crate::trace::Holding;
use crate::{
    AbilityId, BoostStat, Direction, Effect, Handler, Moment, Question, RollId, RollTarget,
    StepError, TypeName,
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
    let Some(boosts) = &own.boosts else {
        return Ok(());
    };
    let name = roll(
        battle,
        hit,
        RollTarget::User,
        question(Some(boosts), None, None),
    );
    if battle
        .dice
        .chance(name, u32::from(own.chance.unwrap_or(100)), 100)?
    {
        boost(battle, hit, true, boosts)?;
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
    // The user's effects can add one, as King's Rock does (Showdown's `ModifyMove`).
    let added: Vec<SecondaryEffect> = effects::of(battle, hit.user)
        .into_iter()
        .filter_map(|(_, hooks)| hooks.added_secondary)
        .filter_map(|add| add(battle, hit.user, hit.usable, &own))
        .collect();
    let mut effects: Vec<&SecondaryEffect> = own.into_iter().chain(&added).collect();
    // Behind a substitute, Showdown asks no one about the side effects: it has no target.
    let shield_dust = AbilityId::new("shielddust").expect("an ability");
    if !behind_substitute && battle.state.pokemon(hit.target).ability() == shield_dust {
        effects.retain(|effect| effect.self_.is_some());
    }
    for effect in effects {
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
                apply(battle, hit, effect)?;
            }
        }
    }
    Ok(())
}

/// What a side effect does once it happens, in Showdown's order: stats, status, a
/// condition, then the user's stats.
fn apply(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    effect: &SecondaryEffect,
) -> Result<(), StepError> {
    if let Some(boosts) = &effect.boosts {
        boost(battle, hit, false, boosts)?;
    }
    if let Some(status) = effect.status {
        give_status(battle, hit, status)?;
    }
    match effect.volatile_status.as_deref() {
        Some("flinch") => {
            // Inner Focus stops it, silently. It lasts until the end of the turn.
            let inner_focus = AbilityId::new("innerfocus").expect("an ability");
            if battle.state.pokemon(hit.target).ability() != inner_focus
                && battle
                    .state
                    .pokemon(hit.target)
                    .volatiles()
                    .get::<Flinch>()
                    .is_none()
            {
                battle.start_volatile(hit.target, Volatile::Flinch(Flinch {}), Some(1));
            }
        }
        Some(other) => {
            return Err(StepError::Unported(Cow::Owned(format!(
                "a side effect's {other}"
            ))));
        }
        None => {}
    }
    // Code of the side effect's own, as Tri Attack's, comes after what its data does.
    // ps-data leaves the code out, so the move's hooks say it's there. Behind a
    // substitute it doesn't run, so Tri Attack picks no status.
    if let Some(code) = hit.usable.attack.and_then(|hooks| hooks.side_effect) {
        let effect = Effect::Move(hit.usable.id);
        battle.trace_handler(effect, Holding::Pokemon(hit.user), Handler::Hit);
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

/// Gives the target a status from a side effect, if it can have it: nothing is said if
/// it can't.
///
/// # Errors
///
/// If the status would start and isn't ported: only paralysis is.
pub(crate) fn give_status(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    status: StatusId,
) -> Result<(), StepError> {
    if !can_have(battle, hit, status) {
        return Ok(());
    }
    if status != StatusId::Par {
        return Err(StepError::Unported(Cow::Owned(format!(
            "status: {}",
            status_name(status)
        ))));
    }
    effects::stops_status(battle, hit.target, status, hit.user)?;
    // Safeguard on the target's side stops it after the target's own effects, saying
    // nothing for a side effect: a side condition sorts with a Speed of 0.
    if moves::safeguard::stops(battle, hit.target, hit.user)? {
        return Ok(());
    }
    battle.set_status_by_side_effect(hit.target, status);
    Ok(())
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

/// Whether a status could start on the target, as far as the effects the engine has
/// can say: Showdown's `setStatus` up to its `SetStatus` event. A Pokémon that already
/// has a status can't get another.
fn can_have(battle: &Battle<'_>, hit: &Hit<'_>, status: StatusId) -> bool {
    let target = battle.state.pokemon(hit.target);
    let has = |kind| target.types().contains(&kind);
    let immune = match status {
        StatusId::Brn => has(TypeName::Fire),
        StatusId::Par => has(TypeName::Electric),
        StatusId::Frz => has(TypeName::Ice) || battle.state.field().weather_is(Weather::SunnyDay),
        StatusId::Psn | StatusId::Tox => {
            let immunity = AbilityId::new("immunity").expect("an ability");
            has(TypeName::Poison) || has(TypeName::Steel) || target.ability() == immunity
        }
        StatusId::Slp => false,
    };
    target.hp() > 0 && target.status().is_none() && !immune
}

const fn status_name(status: StatusId) -> &'static str {
    match status {
        StatusId::Brn => "brn",
        StatusId::Frz => "frz",
        StatusId::Par => "par",
        StatusId::Psn => "psn",
        StatusId::Slp => "slp",
        StatusId::Tox => "tox",
    }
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
