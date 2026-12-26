//! Emergency Exit: its holder leaves once its HP falls from above half to half or below,
//! and its player chooses who comes in partway through the turn.
//!
//! Showdown has no single moment for it. Its `EmergencyExit` event is run at set places,
//! each with the HP its holder had before, and nowhere else, so HP lost elsewhere, as to
//! confusion or Liquid Ooze, never makes the holder leave:
//!
//! - at the end of a switch-in action (`runSwitch`), for the Pokémon whose action it
//!   is, with its HP before entry hazards;
//! - at the end of the turn, for everyone on the field, with their HP before it;
//! - in a move, for its user: after the targets react to a hit, as Rocky Helmet hurts it,
//!   with its HP from before (`one_hit.rs`); after its recoil (`drain_and_recoil.rs`);
//!   after a failed attack, as after a crash (`attack.rs`); and after Life Orb hurts it
//!   (`AfterMoveSecondarySelf`), if the attack hit and wasn't aimed at the user;
//! - once a move's hits are done, after the `AfterMoveSecondary` event, for each target
//!   with HP left, even of a status move (`status_move.rs`). Showdown counts its HP
//!   before as what it was left with the last time it lost any this turn plus the
//!   damage the hits did, so HP a berry healed in between isn't counted, and a Pokémon
//!   hurt earlier in the turn can leave after losing HP that wasn't counted, as to Pain
//!   Split.
//!
//! The event runs through the event runner (`event_runner.rs`), as Showdown's `runEvent`:
//! the Pokémon's own effects, its side's conditions and the field's, each from its hook
//! table ([`Hooks::emergency_exit`]), called with the Pokémon and its HP before. Only
//! Emergency Exit answers it among the effects ported (`effects/abilities/`), and a
//! Pokémon has one ability, so nothing can tie and the event has no roll name
//! ([`Battle::run_untied_event`]); Showdown's `onAllyEmergencyExit`, `onFoeEmergencyExit`
//! and `onAnyEmergencyExit` aren't given by any effect in Champions. A handler marks
//! its holder to switch out, as an Eject Button does (`self_switch.rs`).
//!
//! Showdown asks for the switch at the end of the action, as for U-turn: after Pursuit's
//! chance, with its check for waiting effects (`Update`), each player with a Pokémon
//! leaving chooses who comes in (`switch_request.rs`, `replacements.rs`). The rest of
//! the turn is kept in the state as Showdown's queue has it, switches and Mega
//! Evolutions included. A Pokémon another switch still to come will bring in can't be
//! chosen, as Showdown counts the queue's switches as already chosen. The switch's line
//! names nothing, and its rolls are named after the moment: `t2:after-p1a:switch-order`
//! after a move, `t2:switch-in:switch-order` after a switch-in, or `t2:end:switch-order`
//! at the end of the turn.
//!
//! When several Pokémon come in together, as replacements do, Showdown runs one
//! switch-in action for all of them, and checks only the first: the others are passed
//! over.
//!
//! Champions' Emergency Exit, unlike the main games', doesn't clear other Pokémon's marks
//! to switch out. So when nothing is left of the turn, and Showdown has marked fainted
//! Pokémon to be replaced before the event, or when two holders leave at once, one
//! request asks for all of them.

use std::ops::ControlFlow;

use crate::attack::Attack;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::state::TurnQueue;
use crate::switch_request::{self, Ending};
use crate::{Handler, PokemonId, StepError};

/// What an effect does when a Pokémon may have lost half its HP, called with that
/// Pokémon and its HP before. It may mark the Pokémon to switch out.
/// Showdown gives no `EmergencyExit` handler a priority, so every one has 0.
pub(crate) type EmergencyExit = fn(&mut Battle<'_>, PokemonId, u16) -> Result<(), StepError>;

impl Battle<'_> {
    /// Showdown's `EmergencyExit` event for one Pokémon, given its HP before. A handler
    /// may mark it to switch out.
    fn emergency_exit_event(&mut self, pokemon: PokemonId, before: u16) -> Result<(), StepError> {
        let hook = |hooks: &Hooks| hooks.emergency_exit.map(|run| (0, run));
        let mut found = event_runner::on_pokemon(self, pokemon, Handler::EmergencyExit, hook);
        found.extend(event_runner::on_side(
            &self.state,
            pokemon.side,
            Handler::EmergencyExit,
            hook,
        ));
        found.extend(event_runner::on_field(
            &self.state,
            Handler::EmergencyExit,
            hook,
        ));
        self.run_untied_event(found, |battle, handler| {
            (handler.hook)(battle, pokemon, before)?;
            Ok(ControlFlow::Continue(()))
        })
    }
}

/// Whether `hp` is more than half of `max`.
pub(crate) fn above_half(hp: u16, max: u16) -> bool {
    u32::from(hp) * 2 > u32::from(max)
}

/// At the end of a switch-in action: checks the first Pokémon that came in, given its HP
/// before, and passes over the rest. Then, if anyone is marked to switch out, stops the
/// turn to ask who replaces them, keeping `queue`, what's left of the turn, if anything
/// (`switch_request.rs`). `fainted` gives the slots of fainted Pokémon to be replaced at
/// the same time, as Showdown marks them first when nothing is left of the turn. Says
/// whether it stopped.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn after_switch_in(
    battle: &mut Battle<'_>,
    entering: &[(PokemonId, u16)],
    queue: Option<TurnQueue>,
    fainted: Option<[[bool; 2]; 2]>,
) -> Result<bool, StepError> {
    let Some(&(first, before)) = entering.first() else {
        return Ok(false);
    };
    battle.emergency_exit_event(first, before)?;
    let position = battle.state.position(first).expect("it's on the field");
    switch_request::ask(battle, fainted, Ending::SwitchIn(position), queue)
}

/// At the end of the turn: checks everyone on the field, given their HP before it, in
/// Showdown's order of sides then slots. Then, if anyone is marked to switch out, stops
/// to ask who replaces them, and the Pokémon in `fainted`'s slots, which Showdown marks
/// first, in one request (`switch_request.rs`). Says whether it stopped.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn at_end(
    battle: &mut Battle<'_>,
    before: &[(PokemonId, u16)],
    fainted: Option<[[bool; 2]; 2]>,
) -> Result<bool, StepError> {
    for &(pokemon, hp) in before {
        battle.emergency_exit_event(pokemon, hp)?;
    }
    switch_request::ask(battle, fainted, Ending::Turn, None)
}

/// After a move's damage to its user, as from a target's Rocky Helmet, its own recoil,
/// a crash or Life Orb: the event for the user, given its HP before.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn after_user_damage(
    battle: &mut Battle<'_>,
    user: PokemonId,
    before: u16,
) -> Result<(), StepError> {
    battle.emergency_exit_event(user, before)
}

/// Once an attack's hits are done, after the `AfterMoveSecondary` event: the event for
/// each target with HP left, in order, given `damage`, the HP the hits took from each:
/// all the hits' with one target, the last hit's with several. Showdown works out the
/// HP before as what the target was left with the last time it lost any this turn
/// (`hurtThisTurn`) plus that damage, so HP healed between hits, or before the event,
/// isn't counted.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn after_hits(
    battle: &mut Battle<'_>,
    damage: &[(PokemonId, u32)],
) -> Result<(), StepError> {
    for &(target, damage) in damage {
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 {
            continue;
        }
        let hurt = u32::from(pokemon.turn_history().hurt.unwrap_or(0));
        let before = u16::try_from(hurt + damage).unwrap_or(u16::MAX);
        battle.emergency_exit_event(target, before)?;
    }
    Ok(())
}

/// Whom Showdown's `EmergencyExit` event runs for once the hits are done, with the HP
/// it counts as taken from each ([`after_hits`]): nobody if no hit affected a
/// target; otherwise every target, with all the hits' damage if it's the only one, or
/// with the last hit's otherwise, even 0; but for Dragon Darts aimed at two, only the
/// target of the hit made last, if it affected it.
pub(crate) fn hits_damage(
    attack: &Attack<'_>,
    hit_any: bool,
    smart_last: Option<(PokemonId, u32)>,
    total: u32,
    last: &[(PokemonId, u32)],
) -> Vec<(PokemonId, u32)> {
    if !hit_any {
        return Vec::new();
    }
    if attack.smart && attack.targets.len() > 1 {
        return smart_last.into_iter().collect();
    }
    if let [target] = attack.targets[..] {
        return vec![(target, total)];
    }
    attack
        .targets
        .iter()
        .map(|&target| {
            let damage = last.iter().find(|&&(id, _)| id == target);
            (target, damage.map_or(0, |&(_, damage)| damage))
        })
        .collect()
}

/// The HP of everyone on the field, by sides then slots, for the checks to compare with.
pub(crate) fn hp_of_active(battle: &Battle<'_>) -> Vec<(PokemonId, u16)> {
    battle
        .state
        .active()
        .into_iter()
        .map(|(_, id)| (id, battle.state.pokemon(id).hp()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::above_half;

    #[test]
    fn exactly_half_is_not_above_half() {
        assert!(!above_half(80, 160));
        assert!(above_half(81, 160));
        assert!(!above_half(80, 161));
        assert!(above_half(81, 161));
    }
}
