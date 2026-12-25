//! The `AfterMoveSecondarySelf` event: what acts once a Pokémon has used an attack that
//! reached a target, as Showdown's `useMoveInner` asks after the move's hits, unless
//! Sheer Force took the move's side effects away or the move strikes later, as Future
//! Sight does (`attack.rs`). Showdown asks it for a status move too, but no ported
//! effect does anything then, so the engine asks it only for attacks.
//!
//! Showdown asks it twice. First the move's own `onAfterMoveSecondarySelf`, with
//! `singleEvent`, so it runs alone, sorted with nothing ([`Battle::run_single_event`]); a
//! move gives it in its hook table (`moves::events`). Then the user's own effects', with
//! `runEvent`, through the event runner (`event_runner.rs`): each answers
//! [`Hooks::after_move_secondary_self`] from its own file, with Showdown's priority, as
//! Life Orb takes HP (`effects/items/lifeorb.rs`, priority 0) and then Shell Bell heals
//! (`effects/items/shellbell.rs`, -1). An ability or item its holder has lost or fainted
//! with by its turn is passed over, as everywhere in the runner.
//!
//! No two ported handlers can tie: they're all a single Pokémon's ability and item, and
//! an ability comes before an item at the same priority. So the event runs with no roll
//! name ([`Battle::run_untied_event`]), and the harness names none either (`names.ts`).
//! No condition in Champions answers it, and Showdown's `onFoeAfterMoveSecondarySelf`,
//! `onAllyAfterMoveSecondarySelf`, `onSourceAfterMoveSecondarySelf` and
//! `onAnyAfterMoveSecondarySelf` aren't given by any effect, so only the user's own
//! handlers are collected.
//!
//! Once Future Sight's hit is over, Showdown runs Life Orb's handler alone, with
//! `singleEvent`, if the move's user is still on the field and holds one
//! ([`life_orb_after_landing`]).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::{Effect, Handler, ItemId, PokemonId, StepError};

/// What an effect does once its holder has used an attack, and its priority: higher goes
/// first. A move's own handler runs alone, so its priority doesn't count.
#[derive(Clone, Copy)]
pub(crate) struct AfterMoveSecondarySelf {
    /// Showdown's `onAfterMoveSecondarySelfPriority`.
    pub priority: i8,
    /// Called with the attack's user and the attack.
    pub run: fn(&mut Battle<'_>, PokemonId, &Used<'_>) -> Result<(), StepError>,
}

/// An attack its user has finished using, for the effects that act afterwards.
pub(crate) struct Used<'a> {
    pub usable: &'a Usable,
    /// The Pokémon it was aimed at last, as Showdown's `target` there.
    pub target: PokemonId,
    /// The Pokémon it reached, once the steps of a hit were done: Showdown's
    /// `hitTargets`, which Magician takes an item from.
    pub targets: &'a [PokemonId],
    /// The HP it took from its targets, over all its hits: Showdown's `totalDamage`.
    pub total_damage: u32,
}

/// Runs the `AfterMoveSecondarySelf` event once `user` has used `attack`: the move's own
/// handler, then the user's effects'.
///
/// # Errors
///
/// If a handler returns one, as when it takes HP, or two handlers tie, which no ported
/// ones can.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    user: PokemonId,
    attack: &Used<'_>,
) -> Result<(), StepError> {
    let id = attack.usable.id;
    if let Some(own) = moves::events(id).after_move_secondary_self {
        battle.run_single_event(
            Effect::Move(id),
            Bearer::Pokemon(user),
            Handler::AfterMoveSecondarySelf,
            |battle| (own.run)(battle, user, attack),
        )?;
    }
    let hook = |hooks: &Hooks| {
        hooks
            .after_move_secondary_self
            .map(|hook| (hook.priority, hook.run))
    };
    let found = event_runner::on_pokemon(battle, user, Handler::AfterMoveSecondarySelf, hook);
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, user, attack)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// Runs Life Orb's handler alone for an attack that landed without being used, as
/// Showdown does once Future Sight's hit is over, if its user is still on the field and
/// holds one: whether or not it hit.
///
/// # Errors
///
/// If the handler returns one, as when it takes HP.
pub(crate) fn life_orb_after_landing(
    battle: &mut Battle<'_>,
    user: PokemonId,
    attack: &Used<'_>,
) -> Result<(), StepError> {
    let life_orb = Effect::Item(ItemId::new("lifeorb").expect("an item"));
    let hook = effects::of(battle, user)
        .into_iter()
        .find(|(effect, _)| *effect == life_orb)
        .and_then(|(_, hooks)| hooks.after_move_secondary_self);
    if let Some(hook) = hook {
        battle.run_single_event(
            life_orb,
            Bearer::Pokemon(user),
            Handler::AfterMoveSecondarySelf,
            |battle| (hook.run)(battle, user, attack),
        )?;
    }
    Ok(())
}
