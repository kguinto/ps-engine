//! Substitute: its user gives a quarter of its maximum HP to make a substitute, which
//! takes the hits meant for it.
//!
//! Its own check (`onTryHit`) fails it if its user has a substitute already
//! (`-fail|p2a: Snorlax|move: Substitute`) or has no more than a quarter of its HP left
//! (`…|[weak]`), saying so with no `[still]`, as it returns `NOT_FAIL`. The move still
//! counts as failed, for Stomping Tantrum next turn (`move_result.rs`). Otherwise it
//! starts a condition on its user, with a quarter of its maximum HP rounded down as the
//! substitute's own HP, saying `-start|p2a: Snorlax|Substitute`, then takes that much
//! from its user with no cause, as Showdown's `directDamage`, which nothing can change.
//!
//! The condition answers Showdown's `TryPrimaryHit` event (`onTryPrimaryHit`, priority
//! -1, run by the event runner: `try_primary_hit.rs`) for a move from someone else that
//! doesn't get past it: one without the `bypasssub` flag, which sound moves have, and
//! not marked by its user's Infiltrator (`effects/abilities/infiltrator.rs`).
//! `hits_substitute` says which. A status move fails at it, with `-fail` and `[still]`,
//! as Showdown's damage calculation gives it no damage. An attack's damage is worked
//! out as usual and taken from the substitute instead, at most what it has left
//! (`take_hit`): the substitute says `-activate|p2a: Snorlax|move: Substitute|[damage]`,
//! or ends (`-end|…|Substitute`), after `-ohko` for a one-hit knockout move. The attack's
//! recoil comes from that damage at once, except Steel Beam's and Struggle's before
//! 2026.6.17 (`drain_and_recoil.rs`), and draining heals by it, rounded up. Then the
//! target's effects that react to a hit on its substitute act (`AfterSubDamage`, through
//! the event runner), as an Air Balloon pops. The target is then left out of the rest of
//! the hit: no damage line, side effects or anything that reacts to damage.
//! The condition lasts until it's broken or its holder leaves the field. As it starts, it
//! ends any partial trapping on its holder, silently (`conditions/partiallytrapped.rs`).
//!
//! Disguise leaves a hit on the substitute critical and as effective as its types make it
//! (`effects/abilities/disguise.rs`). Moves such as Knock Off react to it in Showdown,
//! but none of those are ported.
//!
//! It also holds the state struct [`Substitute`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::ops::ControlFlow;

use ps_data::MoveCategory;

use super::{MoveHooks, OwnTryHit};
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile, partiallytrapped};
use crate::damage::{self, Hit};
use crate::drain_and_recoil;
use crate::effects::Hooks;
use crate::event_runner;
use crate::hit_immunity;
use crate::moves::{self, Usable};
use crate::status_guards::Refusal;
use crate::status_move;
use crate::trace::Bearer;
use crate::try_primary_hit::{Struck, TryPrimaryHit};
use crate::{Arg, Effect, Handler, LineKind, MoveId, PokemonId, StepError, Tag};

/// What the condition does beyond taking hits: it lasts until it's broken.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

fn effect() -> Effect {
    Effect::Move(MoveId::new("substitute").expect("Substitute is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Act(|battle, user, _| {
        let pokemon = battle.state.pokemon(user);
        let max = pokemon.stats().hp;
        let has = pokemon.volatiles().get::<Substitute>().is_some();
        // Showdown compares with a quarter exactly, not rounded.
        if has || u32::from(pokemon.hp()) * 4 <= u32::from(max) || max == 1 {
            let mut args = vec![battle.pokemon_arg(user), Arg::Effect(effect())];
            if !has {
                args.push(Arg::Tag(Tag::Weak, None));
            }
            battle.add(LineKind::Fail, args);
            return Ok(Some(Refusal::Quiet));
        }
        Ok(None)
    })),
    hit: |battle, user, _| {
        let max = battle.state.pokemon(user).stats().hp;
        start(battle, user, false);
        direct_damage(battle, user, u32::from(max / 4));
        Ok(HitOutcome::Did)
    },
};

/// Starts a substitute on a Pokémon, with a quarter of its maximum HP rounded down as
/// its own, saying so: `-start|p2a: Snorlax|Substitute`, with `[from] move: Shed Tail`
/// if Shed Tail made it. It ends any partial trapping on the Pokémon, silently
/// (`conditions/partiallytrapped.rs`).
pub(crate) fn start(battle: &mut Battle<'_>, user: PokemonId, by_shed_tail: bool) {
    let quarter = battle.state.pokemon(user).stats().hp / 4;
    battle.start_volatile(user, Volatile::Substitute(Substitute { hp: quarter }), None);
    let mut args = vec![battle.pokemon_arg(user), Arg::BareEffect(effect())];
    if by_shed_tail {
        let shed_tail = MoveId::new("shedtail").expect("Shed Tail is a move");
        args.push(Arg::from_effect(Effect::Move(shed_tail)));
    }
    battle.add(LineKind::VolatileStart, args);
    // Showdown's `onStart` frees it from partial trapping, silently.
    partiallytrapped::end_silently(battle, user);
}

/// Takes HP from a Pokémon with no cause, as Showdown's `directDamage`,
/// which nothing can change: a substitute's maker, or Belly Drum's user. Neither can
/// faint from it, as each has more HP than it gives, so it doesn't check for fainting.
pub(crate) fn direct_damage(battle: &mut Battle<'_>, user: PokemonId, amount: u32) {
    // Showdown does nothing for 0.
    if amount == 0 {
        return;
    }
    let amount = u16::try_from(amount).unwrap_or(u16::MAX);
    let hp = battle.state.pokemon(user).hp().saturating_sub(amount);
    battle.set_hp(user, hp);
    let args = vec![battle.pokemon_arg(user), Arg::Hp(battle.hp_info(user))];
    battle.add_with_hp(user, LineKind::Damage, args);
}

/// What the condition does at the moments the event runner runs: it takes the hits meant
/// for its holder (`onTryPrimaryHit`, priority -1).
pub(crate) const EVENTS: Hooks = Hooks {
    try_primary_hit: Some(TryPrimaryHit {
        priority: -1,
        run: take_hit,
    }),
    ..Hooks::NONE
};

/// Whether a Pokémon has a substitute.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Substitute>()
        .is_some()
}

/// Whether a move from `user` would hit `target`'s substitute rather than `target`: the
/// target has one, the move is someone else's, it doesn't have the `bypasssub` flag, and
/// it doesn't `infiltrate`, as its user's Infiltrator makes it.
pub(crate) fn hits_substitute(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    // Pollen Puff aimed at an ally gets past it: its `onTryHit` sets `move.infiltrates`
    // as it takes away the move's power (`moves/pollenpuff.rs`).
    let infiltrates = usable
        .attack
        .and_then(|hooks| hooks.powerless)
        .is_some_and(|powerless| powerless(battle, user, target));
    target != user
        && !infiltrates
        && battle
            .state
            .pokemon(target)
            .volatiles()
            .get::<Substitute>()
            .is_some()
        && !usable.bypasses_sub
        && !battle.move_infiltrates()
}

/// Takes damage from the target's substitute rather than the target, and says what came
/// of it, as the condition's `onTryPrimaryHit`. Returns what the substitute took.
pub(crate) fn take(battle: &mut Battle<'_>, target: PokemonId, damage: u32, ohko: bool) -> u32 {
    let Some(&Substitute { hp }) = battle.state.pokemon(target).volatiles().get::<Substitute>()
    else {
        return 0;
    };
    let taken = damage.min(u32::from(hp));
    let left = u16::try_from(u32::from(hp) - taken).expect("it's at most what it had");
    if left == 0 {
        if ohko {
            battle.add(LineKind::Ohko, Vec::new());
        }
        battle.remove_condition(At::Volatile(target, "substitute"));
        let args = vec![battle.pokemon_arg(target), Arg::BareEffect(effect())];
        battle.add(LineKind::VolatileEnd, args);
    } else {
        battle.change_volatile(target, Volatile::Substitute(Substitute { hp: left }));
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(effect()),
            Arg::Tag(Tag::Damage, None),
        ];
        battle.add(LineKind::Activate, args);
    }
    taken
}

/// Whether the holder's substitute takes a hit, and if so, what comes of it, as the
/// condition's `onTryPrimaryHit`: a status move fails at it, and an attack's damage is
/// worked out as usual and taken from the substitute, then the attack's recoil comes
/// from what it took at once, and draining heals by it, rounded up.
///
/// # Errors
///
/// If a roll for the damage can't be made, or the damage needs something unported.
fn take_hit(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
) -> Result<Struck, StepError> {
    let usable = hit.usable;
    if !hits_substitute(battle, usable, hit.user, holder) {
        return Ok(Struck::Target);
    }
    if usable.category == MoveCategory::Status {
        status_move::fail(battle, hit.user)?;
        return Ok(Struck::Failed);
    }
    let data = usable.data;
    // Showdown's damage calculation checks type immunity first, which the first hit has
    // passed already; a later hit of a multi-hit move could find the target immune.
    // No Champions battle reaches it: a hit on the substitute doesn't damage its holder,
    // so nothing that reacts to damage runs between hits, and nothing else in Champions
    // changes a target's types or grounding, or the move's type, in the middle of a move.
    // Showdown's other way to fail here, `getDamage` giving no damage, needs a power of 0
    // (`damage/base_power.rs`).
    if !hit_immunity::immunity(battle, usable, hit.target, true) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a move whose target behind a substitute has become immune to it",
        )));
    }
    let damage = damage::damage(battle, hit)?.amount;
    let taken = take(battle, hit.target, damage, data.ohko.is_some());
    if drain_and_recoil::taken_from_substitute(battle, usable) {
        drain_and_recoil::recoil(battle, hit.user, usable, taken, false)?;
    }
    if let Some((numerator, denominator)) = data.drain
        && taken > 0
    {
        let healed = (taken * numerator).div_ceil(denominator);
        drain_and_recoil::drain(battle, hit.user, healed, hit.target)?;
    }
    after_sub_damage(battle, hit)?;
    Ok(Struck::Substitute)
}

/// Runs Showdown's `AfterSubDamage` for a hit on the target's substitute: the move's own
/// handler alone first (`singleEvent`), as Ice Spinner's clears the terrain, then
/// the target's effects', as an Air Balloon pops, through the event runner. No other
/// effect in Champions answers it, and only an item does, so nothing can tie and the
/// event has no roll name.
///
/// # Errors
///
/// If a handler returns one.
fn after_sub_damage(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<(), StepError> {
    if let Some(own) = moves::events(hit.usable.id).after_sub_damage {
        battle.run_single_event(
            Effect::Move(hit.usable.id),
            Bearer::Pokemon(hit.user),
            Handler::AfterSubDamage,
            |battle| own(battle, hit.target),
        )?;
    }
    let found = event_runner::on_pokemon(battle, hit.target, Handler::AfterSubDamage, |hooks| {
        hooks.after_sub_damage.map(|run| (0, run))
    });
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, hit.target)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// A substitute's state: the HP it has left, as Showdown's `effectState.hp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Substitute {
    /// What it can still take.
    pub hp: u16,
}
