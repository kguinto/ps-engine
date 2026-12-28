//! One hit of an attack on every target it reached: Showdown's `spreadMoveHit`, which
//! `attack.rs` runs for each hit.
//!
//! First the attack's own `onTryHit` runs, at the first target only, as Champions'
//! `spreadMoveHit` does, as Poltergeist names the target's item. Then the hit goes
//! through every target in steps: first Showdown's `TryPrimaryHit` event for each
//! (`try_primary_hit.rs`), where the user's effects act, as a gem is used up, then a
//! target's substitute takes the hit instead, if the move doesn't get past it
//! (`moves/substitute.rs`). Such a target is left out of the rest of the hit, though its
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
//! Pollen Puff's healing (`moves.rs`'s `AttackHooks`), and the target's effects that
//! react to being hit, as Anger Point to a critical hit (Showdown's `Hit`). Then come
//! changes to the user's stats and side effects (`side_effects.rs`), with a move such as
//! U-turn marking its user to switch out before them (`self_switch.rs`), then a move
//! such as Dragon Tail marks its targets to be forced out (`drag.rs`), then the targets'
//! effects that react to being hurt (Showdown's `DamagingHit`, run by the event runner),
//! such as Rough Skin and Air Balloon, and Counter's and Mirror Coat's conditions, which
//! note the hit (`moves/counter.rs`), then the attack's own code for after hurting
//! them, as Knock Off's, then the `EmergencyExit` event for the user, with its HP from
//! before the targets reacted (`emergency_exit.rs`), then, before 2026.6.17, Steel
//! Beam's cost (`moves/steelbeam.rs`), and last the check for effects waiting to act.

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
use crate::emergency_exit;
use crate::event_runner;
use crate::hit_immunity;
use crate::moves::{self, AttackHooks};
use crate::side_effects;
use crate::trace::Bearer;
use crate::try_primary_hit::{self, Struck};
use crate::{Effect, Handler, LineKind, PokemonId, StepError, Tag};

/// One hit on every target, returning each target it did damage to, even 0, with the
/// HP it took, or `None` if the hit affected none of them and failed, which ends the
/// attack's hits. `earlier_damage` is the HP the attack's earlier hits took.
pub(crate) fn hit(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    number: Option<u8>,
    bond_again: bool,
    earlier_damage: u32,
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
            earlier_damage,
            smart: attack.smart,
            effectiveness: None,
        })
        .collect();
    // The move's own `onTryHit`, which Champions' `spreadMoveHit` runs alone at the
    // first target only, as Poltergeist names the target's item.
    if let Some(try_hit) = attack.usable.attack.and_then(|hooks| hooks.try_hit)
        && let Some(&first) = attack.targets.first()
    {
        let (user, effect) = (attack.user, Effect::Move(attack.usable.id));
        battle.run_single_event(effect, Bearer::Pokemon(user), Handler::TryHit, |battle| {
            try_hit(battle, user, first)
        })?;
    }
    // Showdown's `TryPrimaryHit`, target by target: the user's effects, then the
    // target's substitute, which takes the hit instead.
    let mut behind = Vec::with_capacity(all.len());
    for hit in &all {
        behind.push(match try_primary_hit::run(battle, hit)? {
            Struck::Target => false,
            Struck::Substitute => true,
            // Only a status move fails at a substitute among the handlers ported, and no
            // Champions battle makes an attack fail there: Showdown's Substitute fails
            // one only when `getDamage` gives no damage, which takes an immune target
            // (`moves/substitute.rs`) or a power of 0 (`damage/base_power.rs`), and its
            // other `TryPrimaryHit` handlers, Aura Break's and Gulp Missile's, never fail.
            Struck::Failed => {
                return Err(StepError::Unported(Cow::Borrowed(
                    "an attack that fails at a target in `TryPrimaryHit`",
                )));
            }
        });
    }
    let Some(Damages {
        immune,
        amounts,
        crits,
        reached,
    }) = damage_each(battle, attack, &all, &behind, number)?
    else {
        return Ok(None);
    };
    let data = attack.usable.data;
    let mut dealt = Vec::with_capacity(reached.len());
    for (hit, &amount) in reached.iter().zip(&amounts) {
        let Some(amount) = amount else {
            dealt.push(None);
            continue;
        };
        let amount = battle.damage_by_attack(hit.target, amount, attack.user)?;
        dealt.push(Some(amount));
        if let Some((numerator, denominator)) = data.drain
            && amount > 0
        {
            // Showdown rounds to the nearest, halves up.
            let healed = round_fraction(amount, numerator, denominator);
            drain_and_recoil::drain(battle, attack.user, healed, hit.target)?;
        }
    }
    run_move_effects(battle, attack, &reached, &crits)?;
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
            battle.force_out(attack.user, hit.target, name)?;
        }
    }
    // Only a hit that did damage, even 0, counts.
    let damaged: Vec<(&Hit<'_>, u32)> = reached
        .iter()
        .zip(&dealt)
        .filter_map(|(hit, amount)| amount.map(|amount| (hit, amount)))
        .collect();
    after_damage(battle, attack, &damaged)?;
    // Before 2026.6.17, Steel Beam's cost comes here, once (`moves/steelbeam.rs`).
    moves::steelbeam::pay_if_owed(battle, attack.user)?;
    battle.check_waiting_in_move(attack, number, None)?;
    Ok(Some(
        damaged
            .iter()
            .map(|&(hit, amount)| (hit.target, amount))
            .collect(),
    ))
}

/// What follows the damage of a hit: the targets' reactions to it, the attack's own code
/// for after hurting them, then, if it hurt any, the `EmergencyExit` event for the user,
/// with its HP from before the reactions, as Rocky Helmet's.
fn after_damage(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    damaged: &[(&Hit<'_>, u32)],
) -> Result<(), StepError> {
    let user_before = battle.state.pokemon(attack.user).hp();
    react_to_damage(battle, damaged)?;
    after_hit(battle, attack, damaged)?;
    if !damaged.is_empty() {
        emergency_exit::after_user_damage(battle, attack.user, user_before)?;
    }
    Ok(())
}

/// The attack's own `onAfterHit`, for each target the hit did damage to, even 0, as
/// Knock Off knocks off the target's item. Champions runs it even when the user has
/// fainted, where Showdown's main games don't.
///
/// # Errors
///
/// If the move's code needs something that isn't ported.
fn after_hit(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    damaged: &[(&Hit<'_>, u32)],
) -> Result<(), StepError> {
    let Some(after_hit) = attack.usable.attack.and_then(|hooks| hooks.after_hit) else {
        return Ok(());
    };
    let effect = Effect::Move(attack.usable.id);
    for &(hit, _) in damaged {
        battle.trace_handler(effect, Bearer::Pokemon(attack.user), Handler::AfterHit);
        after_hit(battle, attack.user, hit.target)?;
    }
    Ok(())
}

/// What the damage calculation gives for each target of a hit.
struct Damages<'a> {
    /// Which targets were immune, of all of them.
    immune: Vec<bool>,
    /// The damage to each target neither behind a substitute nor immune, in order:
    /// `None` for an attack with no power against it.
    amounts: Vec<Option<u32>>,
    /// Whether each of those was a critical hit.
    crits: Vec<bool>,
    /// Those targets' hits, each with its type effectiveness, if the calculation got that
    /// far.
    reached: Vec<Hit<'a>>,
}

/// Checks that the move can still affect each target not behind a substitute, then
/// works out the damage to each that it can: Showdown's `getSpreadDamage`. Gives
/// nothing if the hit affected none of its targets, having said it failed.
///
/// Showdown's damage calculation checks type immunity first. Every target passed that
/// before the first hit, but a later hit can find one immune, as when Symbiosis has just
/// given it an Air Balloon.
fn damage_each<'a>(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    all: &[Hit<'a>],
    behind: &[bool],
    number: Option<u8>,
) -> Result<Option<Damages<'a>>, StepError> {
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    let mut immune = vec![false; all.len()];
    let mut amounts = Vec::with_capacity(all.len());
    let mut crits = Vec::with_capacity(all.len());
    let mut reached = Vec::with_capacity(all.len());
    for ((hit, &behind), immune) in all.iter().zip(behind).zip(&mut immune) {
        if behind {
            continue;
        }
        if !hit_immunity::immunity(battle, attack.usable, hit.target, true) {
            *immune = true;
            continue;
        }
        let powerless = hooks
            .powerless
            .is_some_and(|powerless| powerless(battle, attack.user, hit.target));
        let (amount, crit, steps) = if powerless {
            (None, false, None)
        } else {
            let calculated = damage::damage(battle, hit)?;
            let found = calculated.effectiveness;
            (Some(calculated.amount), calculated.crit, found)
        };
        amounts.push(amount);
        crits.push(crit);
        reached.push(Hit {
            effectiveness: steps,
            ..*hit
        });
    }
    if !immune.iter().all(|&immune| immune) {
        return Ok(Some(Damages {
            immune,
            amounts,
            crits,
            reached,
        }));
    }
    // Showdown gives up on the whole attack if its first hit affects none of its targets,
    // which can't happen when every target has just passed the same check: Showdown's
    // `hitStepTypeImmunity` has just dropped every immune target, and nothing runs
    // between it and the first hit.
    if number.is_none_or(|number| number == 1) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a first hit that affects none of its targets",
        )));
    }
    let user = battle.pokemon_arg(attack.user);
    battle.add(LineKind::Fail, vec![user]);
    battle.attr_last_move(Tag::Still, None)?;
    Ok(None)
}

/// Showdown's `runMoveEffects`, target by target: the condition the move's data asks
/// for, then its own `onHit`, then the target's effects' (`Hit`). `crits` says which hits
/// were critical.
///
/// # Errors
///
/// If an effect needs something that isn't ported.
fn run_move_effects(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    reached: &[Hit<'_>],
    crits: &[bool],
) -> Result<(), StepError> {
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    for (hit, &crit) in reached.iter().zip(crits) {
        if moves::partially_traps(attack.usable.data) {
            partiallytrapped::start(battle, hit.target, attack.user, attack.usable.id)?;
        }
        if let Some(hit_hook) = hooks.hit {
            let effect = Effect::Move(attack.usable.id);
            battle.trace_handler(effect, Bearer::Pokemon(attack.user), Handler::Hit);
            hit_hook(battle, attack.user, hit.target)?;
        }
        react_to_hit(battle, hit, crit)?;
    }
    Ok(())
}

/// The effects of a target that react to being hit, as Anger Point does to a critical
/// hit: Showdown's `Hit` event, with the target's `onHit` handlers, run by the event
/// runner, after an attack and after a status move (`status_move.rs`). No ported effect
/// has `onSourceHit`, `onAllyHit`, `onFoeHit` or `onAnyHit`. Those with an `onHit` of
/// their own are two abilities, Anger Point and Own Tempo, and the conditions of Focus
/// Punch and Beak Blast, which only a Pokémon about to use that move has, so no two
/// can tie, and no roll is named. Champions' Encore can change a Pokémon's move after
/// one of those conditions has started, starting the other's, but only into a move the
/// Pokémon knows, and only Toucannon learns Beak Blast, which can't learn Focus Punch
/// (ps-data's learnsets, as Showdown's Champions learnsets). Showdown's Protect-like
/// conditions have an `onHit` too, but it acts only on Z-Moves and Max Moves, which
/// Champions doesn't have.
///
/// # Errors
///
/// If an effect needs something that isn't ported.
pub(crate) fn react_to_hit(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    crit: bool,
) -> Result<(), StepError> {
    let found = event_runner::on_pokemon(battle, hit.target, Handler::Hit, |hooks| {
        hooks.hit.map(|react| (0, react))
    });
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, hit.target, hit, crit)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// The effects of the targets that react to being hurt by the hit, and of the user that
/// react to hurting them: Showdown's `DamagingHit`, run as one event across every target
/// hurt, even by 0 HP, by the event runner, from each effect's hook table
/// ([`crate::effects::Hooks::damaging_hit`] and
/// [`crate::effects::Hooks::source_damaging_hit`]).
///
/// Showdown asks, target by target, each target's own effects, in the order its
/// `findEventHandlers` finds them: its status, its conditions, such as Counter's
/// (`moves/counter.rs`), its ability, its item, then its slot's conditions; then the
/// user's `onSourceDamagingHit`, as Poison Touch has, once for each target. No ported
/// effect has `onAllyDamagingHit`, `onFoeDamagingHit`, `onAnyDamagingHit` or a side's or
/// the field's `onDamagingHit`, and an unported ability stops the battle as its holder
/// comes in. It sorts the handlers without Speed and without a shuffle
/// (`compareLeftToRightOrder`), so no roll is made ([`Battle::run_left_to_right_event`]):
/// by their order (`onDamagingHitOrder`), as Rough Skin's comes before the rest, then by
/// the target's place among those hurt, then in the order they were found.
///
/// # Errors
///
/// If an effect needs something that isn't ported.
fn react_to_damage(battle: &mut Battle<'_>, damaged: &[(&Hit<'_>, u32)]) -> Result<(), StepError> {
    let mut found = Vec::new();
    for (place, &(hit, _)) in damaged.iter().enumerate() {
        let own = event_runner::on_pokemon(battle, hit.target, Handler::DamagingHit, |hooks| {
            hooks
                .damaging_hit
                .map(|react| (0, (place, react, hit.target)))
        });
        let user =
            event_runner::on_pokemon(battle, hit.user, Handler::SourceDamagingHit, |hooks| {
                hooks
                    .source_damaging_hit
                    .map(|react| (0, (place, react, hit.user)))
            });
        found.extend(own.into_iter().chain(user).map(|mut handler| {
            handler.place.order = handler.hook.1.order;
            handler
        }));
    }
    battle.run_left_to_right_event(found, |battle, handler| {
        let (place, react, holder) = handler.hook;
        let (hit, amount) = damaged[place];
        (react.run)(battle, holder, hit, amount)?;
        Ok(ControlFlow::Continue(()))
    })
}
