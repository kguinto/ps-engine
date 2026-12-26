//! The `TryHitSide` event: what reacts as a move aimed at a side or a team, such as Heal
//! Bell, is about to act, once it's ready to hit. Showdown asks it in `tryMoveHit`,
//! after `PrepareHit` (`prepare_hit.rs`), of the first Pokémon on the side the move is
//! aimed at (`reach.rs`), which only says which side that is. A move aimed at the whole
//! field asks `TryHitField` instead, which nothing in Champions handles.
//!
//! Of the handlers Showdown's `findEventHandlers` collects for it, only the
//! `onAllyTryHitSide` of the Pokémon on that side ([`Hooks::ally_try_hit_side`]) exist
//! in Champions: Soundproof's says its holder is immune to a sound move such as Heal
//! Bell, without stopping it, and Sap Sipper's would take an ally's Grass move aimed at
//! their side, which no move in Champions is (`effects/abilities/`). No ported handler
//! stops the move, so the event can't: Magic Bounce's would, by bouncing a hazard back.
//!
//! Showdown shuffles handlers tied for Speed, as two Soundproof allies are, which the
//! event runner settles with the roll named after the move's use, such as
//! `t3:p1a:healbell:try-hit-side:effect-order`; the harness names Showdown's shuffle the
//! same way (`names.ts`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{Handler, PokemonId, RollId, SideId, StepError};

/// What an effect does as a move aimed at its holder's side or team is about to act,
/// and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct AllyTryHitSide {
    /// Showdown's `onAllyTryHitSidePriority`.
    pub priority: i8,
    /// Called with the effect's holder and the move.
    pub run: fn(&mut Battle<'_>, Bearer, &SideMove<'_>) -> Result<(), StepError>,
}

/// A move aimed at a side or a team, as a `TryHitSide` handler sees it.
pub(crate) struct SideMove<'a> {
    /// The move.
    pub usable: &'a Usable,
    /// Its user.
    pub user: PokemonId,
    /// The side it's aimed at, the side of Showdown's `target` in this event, the first
    /// Pokémon there.
    pub side: SideId,
}

/// Runs the `TryHitSide` event for `user`'s move, aimed at `side`, settling ties
/// with the roll `name`.
///
/// # Errors
///
/// If a handler returns one, or a tie can't be settled.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    side: SideId,
    name: RollId,
) -> Result<(), StepError> {
    let mut found = Vec::new();
    for (_, holder) in battle.state.active() {
        if holder.side != side || battle.fainted(holder) {
            continue;
        }
        let ally = |hooks: &Hooks| {
            hooks
                .ally_try_hit_side
                .map(|hook| (hook.priority, hook.run))
        };
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AllyTryHitSide,
            ally,
        ));
    }
    let side_move = SideMove { usable, user, side };
    battle.run_event(name, found, |battle, handler| {
        (handler.hook)(battle, handler.holder, &side_move)?;
        Ok(ControlFlow::Continue(()))
    })
}
