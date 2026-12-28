//! A hit's type effectiveness: Showdown's `runEffectiveness`, with its `Effectiveness`
//! event.
//!
//! Each of the target's types is taken in turn: the type chart gives the move's
//! effectiveness against it in steps, 1 for super effective and -1 for resisted, which
//! the move's own code can change first (`onEffectiveness`), as Freeze-Dry makes itself
//! super effective against Water and Flying Press adds Flying's effectiveness to its
//! own, and then the target's effects, as Iron Ball makes a Ground move neutral against
//! a Flying type and Disguise makes every hit neutral. The steps for each
//! type are added up and kept between -6 and 6. A typeless move, as Struggle, is
//! neutral against every type, but the effects are still asked.
//!
//! Showdown runs the event once for each type, through the event runner
//! (`event_runner.rs`), and stops asking once a handler makes it 0. It asks the target's
//! own handlers; its allies', foes' and everyone's would be asked too, but no effect in
//! Champions has one. The move's own handler runs alone before them, with `singleEvent`
//! ([`Battle::run_single_event`]), from its hook table (`moves::events`). The
//! target's handlers can't tie with each other, as only one Pokémon's effects are asked
//! and no two of its ported effects with one have the same sub-order, so the harness has
//! no name for a tie there and the engine rolls none ([`Battle::run_untied_event`]).
//!
//! Showdown runs the same for Stealth Rock's damage, as a Rock move, but no ported
//! handler changes it for a status move, so `moves/stealthrock.rs` reads the type chart
//! itself.

use std::ops::ControlFlow;

use super::Hit;
use crate::battle::Battle;
use crate::event_runner;
use crate::moves;
use crate::trace::Bearer;
use crate::type_chart;
use crate::{Effect, Handler, PokemonId, StepError, TypeName};

/// How an effect changes a move's effectiveness against one of its holder's types, and
/// its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct Effectiveness {
    /// Showdown's `onEffectivenessPriority`.
    pub priority: i8,
    /// The effectiveness in steps it gives, given the holder, the type, the hit and the
    /// effectiveness so far, or `None` to leave it. It can note something in its holder's
    /// state, as Disguise did before patch 2026.6.17.
    pub run: fn(&mut Battle<'_>, PokemonId, TypeName, &Hit<'_>, i8) -> Option<i8>,
}

/// The hit's type effectiveness in steps, 1 for super effective and -1 for resisted:
/// Showdown's `typeMod`.
///
/// # Errors
///
/// If two of the target's effects tie after all.
pub(crate) fn effectiveness(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<i8, StepError> {
    let types = battle.state.pokemon(hit.target).types().to_vec();
    let mut total = 0;
    for defending in types {
        let mut steps = hit.kind().map_or(0, |kind| {
            type_chart::effectiveness(battle.patch, kind, &[defending])
        });
        if let Some(own) = moves::events(hit.usable.id).effectiveness {
            let effect = Effect::Move(hit.usable.id);
            let holder = Bearer::Pokemon(hit.target);
            steps = battle.run_single_event(effect, holder, Handler::Effectiveness, |battle| {
                Ok((own.run)(battle, hit.target, defending, hit, steps).unwrap_or(steps))
            })?;
        }
        let found = event_runner::on_pokemon(battle, hit.target, Handler::Effectiveness, |hooks| {
            hooks.effectiveness.map(|hook| (hook.priority, hook.run))
        });
        battle.run_untied_event(found, |battle, handler| {
            let Some(next) = (handler.hook)(battle, hit.target, defending, hit, steps) else {
                return Ok(ControlFlow::Continue(()));
            };
            steps = next;
            Ok(if steps == 0 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            })
        })?;
        total += steps;
    }
    Ok(total.clamp(-6, 6))
}
