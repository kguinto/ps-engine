//! One hit of an attack on every target it reached: Showdown's `spreadMoveHit`, which
//! `attack.rs` runs for each hit.
//!
//! The hit goes through every target in steps: the user's effects act as it's about to
//! hit each target, as a gem is used up, then a target's substitute takes the hit
//! instead, if the move doesn't get past it (Showdown's `TryPrimaryHit`,
//! `moves/substitute.rs`). Such a target is left out of the rest of the hit, though its
//! side effects still take their rolls. Then, target by target, the move is checked
//! again for whether it can affect the target (`hit_immunity.rs`), as Showdown's damage
//! calculation does: every target passed before the first hit, but one can have become
//! immune since, as when Symbiosis gives it an Air Balloon, which leaves it out of the
//! rest of the hit. A hit that affects none of its targets fails (`-fail`), and nothing
//! else happens in it. Otherwise the damage to each target is worked out (`damage.rs`),
//! then dealt, writing a `-damage` line even when it's 0, as Showdown does, with a
//! draining move healing its user after each by a share of the HP it took
//! (`drain_and_recoil.rs`). An attack with no power against a target, as Pollen Puff
//! against an ally, does no damage to it and writes no line. Then, target by target, the
//! condition the attack's data asks for starts, as Whirlpool's partial trapping
//! (`conditions/partiallytrapped.rs`), and the attack's own code for hitting runs, as
//! Pollen Puff's healing (`moves.rs`'s `AttackHooks`). Then come
//! changes to the user's stats and side effects (`side_effects.rs`), with a move such as
//! U-turn marking its user to switch out before them (`self_switch.rs`), then a move
//! such as Dragon Tail marks its targets to be forced out (`drag.rs`), then the targets'
//! effects that react to being hurt (Showdown's `DamagingHit`), such as Rough Skin and
//! Air Balloon, with Counter's and Mirror Coat's note of the hit (`moves/counter.rs`),
//! and last the check for effects waiting to act.

use std::borrow::Cow;
use std::ops::ControlFlow;

use ps_data::SelfSwitch;

use crate::arithmetic::round_fraction;
use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::conditions::partiallytrapped;
use crate::damage::{self, Hit};
use crate::drag;
use crate::drain_and_recoil;
use crate::effects;
use crate::event_runner;
use crate::hit_immunity;
use crate::moves::{self, AttackHooks, counter, substitute};
use crate::side_effects;
use crate::trace::Bearer;
use crate::{Arg, Effect, Handler, LineKind, PokemonId, Question, StepError, Tag};

/// One hit on every target, returning each target it did damage to, even 0, with the
/// HP it took, or `None` if the hit affected none of them and failed, which ends the
/// attack's hits.
pub(crate) fn hit(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    number: Option<u8>,
    bond_again: bool,
) -> Result<Option<Vec<(PokemonId, u32)>>, StepError> {
    let effect = Effect::Move(attack.usable.id).name();
    let all: Vec<Hit<'_>> = attack
        .targets
        .iter()
        .map(|&target| Hit {
            usable: attack.usable,
            user: attack.user,
            target,
            spread: attack.spread,
            bond_again,
            moment: attack::moment(battle, attack.position, effect, attack.user, target, number),
            occurrence: attack.occurrence,
        })
        .collect();
    // Showdown's `TryPrimaryHit`, target by target: the user's effects, then the
    // target's substitute, which takes the hit instead.
    let mut behind = Vec::with_capacity(all.len());
    for hit in &all {
        try_primary_hit(battle, hit)?;
        behind.push(substitute::hit(battle, attack, hit)?);
    }
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    let Some(Damages { immune, amounts }) = damage_each(battle, attack, &all, &behind, number)?
    else {
        return Ok(None);
    };
    let reached: Vec<Hit<'_>> = all
        .iter()
        .zip(behind.iter().zip(&immune))
        .filter_map(|(hit, (&behind, &immune))| (!behind && !immune).then_some(Hit { ..*hit }))
        .collect();
    let data = attack.usable.data;
    let mut dealt = Vec::with_capacity(reached.len());
    for (hit, &amount) in reached.iter().zip(&amounts) {
        let Some(amount) = amount else {
            dealt.push(None);
            continue;
        };
        let amount = battle.damage(hit.target, amount, None)?;
        dealt.push(Some(amount));
        if let Some((numerator, denominator)) = data.drain
            && amount > 0
        {
            // Showdown rounds to the nearest, halves up.
            let healed = round_fraction(amount, numerator, denominator);
            drain_and_recoil::drain(battle, attack.user, healed, hit.target);
        }
    }
    // Showdown's `runMoveEffects`, target by target: the condition the move's data asks
    // for, then its own `onHit`.
    for hit in &reached {
        if moves::partially_traps(data) {
            partiallytrapped::start(battle, hit.target, attack.user, attack.usable.id)?;
        }
        if let Some(hit_hook) = hooks.hit {
            let effect = Effect::Move(attack.usable.id);
            battle.trace_handler(effect, Bearer::Pokemon(attack.user), Handler::Hit);
            hit_hook(battle, attack.user, hit.target)?;
        }
    }
    // U-turn marks its user to switch out, as Showdown's `runMoveEffects` does.
    if data.self_switch == Some(SelfSwitch::Yes) {
        battle.switch_out(attack.user, attack.usable.id);
    }
    // The user's stat changes come once per hit, whatever the number of targets, even if
    // a substitute took it.
    let first = all
        .iter()
        .zip(&immune)
        .find_map(|(hit, &immune)| (!immune).then_some(hit))
        .expect("a hit that affects none of its targets has failed");
    side_effects::self_drops(battle, first)?;
    for ((hit, &behind), &immune) in all.iter().zip(&behind).zip(&immune) {
        if !immune {
            side_effects::secondaries(battle, hit, behind)?;
        }
    }
    if data.force_switch == Some(true) {
        for hit in &reached {
            let name = drag::roll_name(battle, hit.moment, attack.occurrence);
            battle.force_out(attack.user, hit.target, name);
        }
    }
    // Only a hit that did damage, even 0, counts.
    let damaged: Vec<(&Hit<'_>, u32)> = reached
        .iter()
        .zip(&dealt)
        .filter_map(|(hit, amount)| amount.map(|amount| (hit, amount)))
        .collect();
    // Counter and Mirror Coat note the hit, as their conditions' `onDamagingHit`, which
    // does nothing else, so its place among the others can't matter.
    for &(hit, amount) in &damaged {
        counter::damaging_hit(battle, hit, amount);
    }
    let hits: Vec<&Hit<'_>> = damaged.iter().map(|&(hit, _)| hit).collect();
    react_to_damage(battle, &hits)?;
    battle.check_waiting_in_move(attack, number, None)?;
    Ok(Some(
        damaged
            .iter()
            .map(|&(hit, amount)| (hit.target, amount))
            .collect(),
    ))
}

/// What the user's effects do as it's about to hit a target, before the damage is
/// worked out: Showdown's `TryPrimaryHit`, as a gem is used up, run by the event runner
/// (`event_runner.rs`). The target's substitute's handler comes after them, at priority
/// -1, and is asked on its own (`moves/substitute.rs`).
fn try_primary_hit(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<(), StepError> {
    let found = event_runner::on_pokemon(battle, hit.user, Handler::SourceTryPrimaryHit, |hooks| {
        hooks.source_try_primary_hit.map(|hook| (0, hook))
    });
    let name = hit.roll(battle, Question::PrimaryHitOrder);
    battle.run_event(name, found, |battle, handler| {
        (handler.hook)(battle, hit.user, hit)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// What the damage calculation gives for each target of a hit.
struct Damages {
    /// Which targets were immune, of all of them.
    immune: Vec<bool>,
    /// The damage to each target neither behind a substitute nor immune, in order:
    /// `None` for an attack with no power against it.
    amounts: Vec<Option<u32>>,
}

/// Checks that the move can still affect each target not behind a substitute, then
/// works out the damage to each that it can: Showdown's `getSpreadDamage`. Gives
/// nothing if the hit affected none of its targets, having said it failed.
///
/// Showdown's damage calculation checks type immunity first. Every target passed that
/// before the first hit, but a later hit can find one immune, as when Symbiosis has just
/// given it an Air Balloon.
fn damage_each(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    all: &[Hit<'_>],
    behind: &[bool],
    number: Option<u8>,
) -> Result<Option<Damages>, StepError> {
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    let mut immune = vec![false; all.len()];
    let mut amounts = Vec::with_capacity(all.len());
    for ((hit, &behind), immune) in all.iter().zip(behind).zip(&mut immune) {
        if behind {
            continue;
        }
        if !hit_immunity::immunity(battle, attack.usable, attack.user, hit.target, true) {
            *immune = true;
            continue;
        }
        let powerless = hooks
            .powerless
            .is_some_and(|powerless| powerless(battle, attack.user, hit.target));
        amounts.push(if powerless {
            None
        } else {
            Some(damage::damage(battle, hit)?)
        });
    }
    if !immune.iter().all(|&immune| immune) {
        return Ok(Some(Damages { immune, amounts }));
    }
    // Showdown gives up on the whole attack if its first hit affects none of its targets,
    // which can't happen when every target has just passed the same check.
    if number.is_none_or(|number| number == 1) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a first hit that affects none of its targets",
        )));
    }
    let user = Arg::Pokemon(battle.pokemon_ref(attack.user));
    battle.add(LineKind::Fail, vec![user]);
    battle.attr_last_move(Tag::Still, None)?;
    Ok(None)
}

/// The effects of the targets that react to being hurt by the hit: Showdown's
/// `DamagingHit`, run as one event across every target hurt, even by 0 HP. Showdown
/// sorts this event's handlers without Speed (`compareLeftToRightOrder`), so nothing is
/// ever tied: by their order (`onDamagingHitOrder`), as Rough Skin's comes before the
/// rest, then by the target's place among those hurt, then as they're found on each
/// target, a condition before its ability before its item.
///
/// # Errors
///
/// If an effect needs something that isn't ported.
fn react_to_damage(battle: &mut Battle<'_>, damaged: &[&Hit<'_>]) -> Result<(), StepError> {
    let mut found = Vec::new();
    for (place, &hit) in damaged.iter().enumerate() {
        for (effect, hooks) in effects::of(battle, hit.target) {
            if let Some(react) = hooks.damaging_hit {
                found.push((place, hit, effect, react));
            }
        }
    }
    // Stable, so effects found in the same place keep the order they were found in.
    found.sort_by_key(|(place, _, effect, react)| {
        (
            react.order.unwrap_or(u8::MAX),
            *place,
            effects::sub_order(*effect),
        )
    });
    for (_, hit, effect, react) in found {
        if effects::still_has(battle, hit.target, effect) {
            let holder = Bearer::Pokemon(hit.target);
            battle.trace_handler(effect, holder, Handler::DamagingHit);
            (react.run)(battle, hit.target, hit)?;
        }
    }
    Ok(())
}
