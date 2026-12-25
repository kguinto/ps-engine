//! Emergency Exit: its holder leaves once its HP falls from above half to half or below,
//! and its player chooses who comes in partway through the turn.
//!
//! Showdown has no single moment for it. Its `EmergencyExit` event is run at set places,
//! each with the HP its holder had before: at the end of a switch-in action
//! (`runSwitch`), for the Pokémon whose action it is, with its HP before entry hazards;
//! at the end of the turn, for everyone on the field, with their HP before it; and after
//! various kinds of damage in a move. The engine has the first two. For the others, it
//! notes each Pokémon with a handler for the event whose HP falls past half
//! (`changes.rs`), and a step stops with an error naming that handler's effect at the
//! end of the action, unless the event has been run for that Pokémon since. So a battle
//! never goes on as though the effect were missing, though it may stop where Showdown
//! wouldn't have used it, as after a Sheer Force attack, or when a Sitrus Berry has healed
//! it back above half in time.
//!
//! The event runs through the event runner (`event_runner.rs`), as Showdown's `runEvent`:
//! the Pokémon's own effects, its side's conditions and the field's, each from its hook
//! table ([`Hooks::emergency_exit`]), called with the Pokémon and its HP before. Only
//! Emergency Exit answers it among the effects ported (`effects/abilities/`), and a
//! Pokémon has one ability, so nothing can tie and the event has no roll name
//! ([`Battle::run_untied_event`]); Showdown's `onAllyEmergencyExit`, `onFoeEmergencyExit`
//! and `onAnyEmergencyExit` aren't given by any effect in Champions. A handler that marks
//! its holder to switch out says so.
//!
//! Showdown asks for the switch at the end of the action, as for U-turn: after Pursuit's
//! chance, with its check for waiting effects (`Update`), the holder's player chooses
//! who comes in while the other waits (`replacements.rs`). The rest of the turn is kept
//! in the state as Showdown's queue has it, switches and Mega Evolutions included.
//! A Pokémon another switch still to come will bring in can't be chosen, as Showdown
//! counts the queue's switches as already chosen. The switch's line names nothing, and
//! its rolls are named after the moment: `t2:switch-in:switch-order`, or
//! `t2:end:switch-order` at the end of the turn.
//!
//! When several Pokémon come in together, as replacements do, Showdown runs one
//! switch-in action for all of them, and checks only the first: the others are passed
//! over.
//!
//! Champions' Emergency Exit, unlike the main games', doesn't clear other Pokémon's marks
//! to switch out. So when nothing is left of the turn, and Showdown has marked fainted
//! Pokémon to be replaced before the event, or when two holders leave at the end of the
//! turn, Showdown asks for all of them in one request. The engine doesn't yet, and stops
//! with an error there.

use std::borrow::Cow;
use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::event_runner;
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::{Effect, Handler, PokemonId, Slot, StepError};

/// What an effect does when a Pokémon may have lost half its HP, called with that
/// Pokémon and its HP before. It says whether it marked the Pokémon to switch out.
/// Showdown gives no `EmergencyExit` handler a priority, so every one has 0.
pub(crate) type EmergencyExit = fn(&mut Battle<'_>, PokemonId, u16) -> Result<bool, StepError>;

impl Battle<'_> {
    /// Notes a Pokémon with a handler for the `EmergencyExit` event whose HP has fallen
    /// from above half to half or below, for a check to look at by the end of the action.
    pub(crate) fn note_hp_change(&mut self, pokemon: PokemonId, from: u16, to: u16) {
        let max = self.state.pokemon(pokemon).stats().hp;
        let crossed = above_half(from, max) && !above_half(to, max) && to > 0;
        if !crossed || self.exit_unchecked.iter().any(|&(id, _)| id == pokemon) {
            return;
        }
        let answering = effects::of(self, pokemon)
            .into_iter()
            .find(|(_, hooks)| hooks.emergency_exit.is_some());
        if let Some((effect, _)) = answering {
            self.exit_unchecked.push((pokemon, effect));
        }
    }

    /// The error for a Pokémon whose HP fell past half where the engine doesn't run the
    /// `EmergencyExit` event, naming the effect that would have answered it, if any. It's
    /// returned at the end of a step even if the battle has just ended, as nothing tells
    /// what Showdown would have done.
    pub(crate) fn exit_unchecked(&self) -> Result<(), StepError> {
        let Some(&(_, effect)) = self.exit_unchecked.first() else {
            return Ok(());
        };
        let name = match effect {
            Effect::Ability(id) => format!("ability: {}", self.patch.abilities[id.as_str()].name),
            Effect::Item(id) => format!("item: {}", self.patch.items[id.as_str()].name),
            Effect::Condition(id) => format!("condition: {}", id.as_str()),
            Effect::Move(id) => format!("move: {}", id.as_str()),
        };
        Err(StepError::Unported(Cow::Owned(format!(
            "{name}, for HP lost other than on coming in or at the end of the turn"
        ))))
    }

    /// Showdown's `EmergencyExit` event for one Pokémon, given its HP before. Says
    /// whether a handler marked it to switch out.
    fn emergency_exit_event(&mut self, pokemon: PokemonId, before: u16) -> Result<bool, StepError> {
        self.exit_unchecked.retain(|&(id, _)| id != pokemon);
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
        let mut leaving = false;
        self.run_untied_event(found, |battle, handler| {
            leaving |= (handler.hook)(battle, pokemon, before)?;
            Ok(ControlFlow::Continue(()))
        })?;
        Ok(leaving)
    }
}

/// Whether `hp` is more than half of `max`.
pub(crate) fn above_half(hp: u16, max: u16) -> bool {
    u32::from(hp) * 2 > u32::from(max)
}

/// At the end of a switch-in action: checks the first Pokémon that came in, given its HP
/// before, and passes over the rest. If it leaves, stops the turn to ask who replaces
/// it, keeping `queue`, what's left of the turn, if anything. `fainted` says whether
/// fainted Pokémon have been marked to be replaced at the same time, as Showdown marks
/// them first when nothing is left of the turn. Says whether it stopped.
///
/// # Errors
///
/// If a handler returns one, or if it leaves while fainted Pokémon are to be replaced.
pub(crate) fn after_switch_in(
    battle: &mut Battle<'_>,
    entering: &[(PokemonId, u16)],
    queue: Option<TurnQueue>,
    fainted: bool,
) -> Result<bool, StepError> {
    for (pokemon, _) in entering {
        battle.exit_unchecked.retain(|(id, _)| id != pokemon);
    }
    let Some(&(first, before)) = entering.first() else {
        return Ok(false);
    };
    if !battle.emergency_exit_event(first, before)? {
        return Ok(false);
    }
    if fainted {
        return Err(with_others());
    }
    stop(battle, first, SwitchCause::ExitOnSwitchIn, queue)?;
    Ok(true)
}

/// At the end of the turn: checks everyone on the field, given their HP before it, in
/// Showdown's order of sides then slots. `fainted` says whether fainted Pokémon have
/// been marked to be replaced, as Showdown marks them first. Says whether the turn
/// stopped to ask who replaces the one leaving.
///
/// # Errors
///
/// If a handler returns one, or if more than one Pokémon is to be replaced: two
/// leaving, or one leaving while fainted Pokémon are to be replaced.
pub(crate) fn at_end(
    battle: &mut Battle<'_>,
    before: &[(PokemonId, u16)],
    fainted: bool,
) -> Result<bool, StepError> {
    let mut leaving = Vec::new();
    for &(pokemon, hp) in before {
        if battle.emergency_exit_event(pokemon, hp)? {
            leaving.push(pokemon);
        }
    }
    let pokemon = match leaving[..] {
        [] => return Ok(false),
        [pokemon] if !fainted => pokemon,
        _ => return Err(with_others()),
    };
    stop(battle, pokemon, SwitchCause::ExitAtEnd, None)?;
    Ok(true)
}

/// The error for a Pokémon leaving while others are to be replaced at the same time.
/// Champions' Emergency Exit, unlike the main games' in Showdown, doesn't clear other
/// Pokémon's marks to switch out, so Showdown asks for all of them in one request,
/// which the engine doesn't make yet.
fn with_others() -> StepError {
    StepError::Unported(Cow::Borrowed(
        "ability: Emergency Exit, while another Pokémon is to be replaced at the same time",
    ))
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

/// Asks who replaces a Pokémon leaving by Emergency Exit, after Pursuit's chance and the
/// check for waiting effects after it.
fn stop(
    battle: &mut Battle<'_>,
    pokemon: PokemonId,
    cause: SwitchCause,
    queue: Option<TurnQueue>,
) -> Result<(), StepError> {
    battle.check_waiting()?;
    let position = battle.state.position(pokemon).expect("it's on the field");
    let mut slots = [[false; 2]; 2];
    let slot = match position.slot {
        Slot::A => 0,
        Slot::B => 1,
    };
    slots[pokemon.side.index()][slot] = true;
    battle.state.progress = Progress::Switch(slots);
    battle.state.rest_of_turn = Some(RestOfTurn {
        turn_ended: queue.is_none(),
        queue: queue.unwrap_or_default(),
        after: position,
        cause,
    });
    Ok(())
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
