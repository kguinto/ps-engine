//! Emergency Exit: its holder leaves once its HP falls from above half to half or below,
//! and its player chooses who comes in partway through the turn.
//!
//! Showdown has no single moment for it. Its `EmergencyExit` event is run at set places,
//! each with the HP its holder had before: at the end of a switch-in action
//! (`runSwitch`), for the Pokémon whose action it is, with its HP before entry hazards;
//! at the end of the turn, for everyone on the field, with their HP before it; and after
//! various kinds of damage in a move. The engine has the first two. For the others, it
//! notes each holder whose HP falls past half (`changes.rs`), and a step stops with an
//! error naming the ability at the end of the action, unless one of the checks here has
//! looked at that Pokémon since. So a battle never goes on as though the ability were
//! missing, though it may stop where Showdown wouldn't have used it, as after a Sheer
//! Force attack, or when a Sitrus Berry has healed it back above half in time.
//!
//! The check needs its holder to have HP, at most half of it now and more than half
//! before, a Pokémon to bring in, and no other switch out waiting. If it passes, every
//! other Pokémon's mark to switch out is cleared, which the engine has nothing to clear
//! for at these places, and the holder is marked: `-activate` with the ability.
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
//! over. At the end of the turn, a holder's mark clears those of fainted Pokémon, which
//! are asked for again once the holder is replaced.

use crate::battle::Battle;
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, Handler, LineKind, PokemonId, Slot, StepError};

/// Emergency Exit.
fn ability() -> AbilityId {
    AbilityId::new("emergencyexit").expect("Emergency Exit is an ability")
}

impl Battle<'_> {
    /// Notes a Pokémon with Emergency Exit whose HP has fallen from above half to half
    /// or below, for a check to look at by the end of the action.
    pub(crate) fn note_hp_change(&mut self, pokemon: PokemonId, from: u16, to: u16) {
        let max = self.state.pokemon(pokemon).stats().hp;
        let crossed = above_half(from, max) && !above_half(to, max) && to > 0;
        if crossed
            && self.has_ability(pokemon, ability().as_str())
            && !self.exit_unchecked.contains(&pokemon)
        {
            self.exit_unchecked.push(pokemon);
        }
    }

    /// The error for a holder of Emergency Exit whose HP fell past half where the
    /// engine doesn't check it, if any. It's returned at the end of a step even if the
    /// battle has just ended, as nothing tells what Showdown would have done.
    pub(crate) fn exit_unchecked(&self) -> Result<(), StepError> {
        if self.exit_unchecked.is_empty() {
            return Ok(());
        }
        Err(StepError::Unported(
            "ability: Emergency Exit, for HP lost other than on coming in or at the end of \
             the turn"
                .into(),
        ))
    }

    /// Showdown's `EmergencyExit` event for one Pokémon, given its HP before: marks it
    /// to switch out and says so if it now has at most half its HP and had more.
    /// Says whether it did.
    fn exit_check(&mut self, pokemon: PokemonId, before: u16) -> bool {
        self.exit_unchecked.retain(|id| *id != pokemon);
        if !self.has_ability(pokemon, ability().as_str()) {
            return false;
        }
        self.trace_handler(
            Effect::Ability(ability()),
            Bearer::Pokemon(pokemon),
            Handler::EmergencyExit,
        );
        let holder = self.state.pokemon(pokemon);
        let max = holder.stats().hp;
        if holder.hp() == 0 || above_half(holder.hp(), max) || !above_half(before, max) {
            return false;
        }
        let leaving = self.switching_out.is_some_and(|(id, _)| id == pokemon);
        if !self.can_bring_in(pokemon.side) || leaving {
            return false;
        }
        let args = vec![
            Arg::Pokemon(self.pokemon_ref(pokemon)),
            Arg::Effect(Effect::Ability(ability())),
        ];
        self.add(LineKind::Activate, args);
        true
    }
}

fn above_half(hp: u16, max: u16) -> bool {
    u32::from(hp) * 2 > u32::from(max)
}

/// At the end of a switch-in action: checks the first Pokémon that came in, given its HP
/// before, and passes over the rest. If it leaves, stops the turn to ask who replaces
/// it, keeping `queue`, what's left of the turn, if anything. Says whether it stopped.
pub(crate) fn after_switch_in(
    battle: &mut Battle<'_>,
    entering: &[(PokemonId, u16)],
    queue: Option<TurnQueue>,
) -> Result<bool, StepError> {
    for (pokemon, _) in entering {
        battle.exit_unchecked.retain(|id| id != pokemon);
    }
    let Some(&(first, before)) = entering.first() else {
        return Ok(false);
    };
    if !battle.exit_check(first, before) {
        return Ok(false);
    }
    stop(battle, first, SwitchCause::ExitOnSwitchIn, queue)?;
    Ok(true)
}

/// At the end of the turn: checks everyone on the field, given their HP before it, in
/// Showdown's order of sides then slots. Only the last to activate leaves, as each
/// clears the marks of those before it. Says whether the turn stopped to ask who
/// replaces it.
pub(crate) fn at_end(
    battle: &mut Battle<'_>,
    before: &[(PokemonId, u16)],
) -> Result<bool, StepError> {
    let mut leaving = None;
    for &(pokemon, hp) in before {
        if battle.exit_check(pokemon, hp) {
            leaving = Some(pokemon);
        }
    }
    let Some(pokemon) = leaving else {
        return Ok(false);
    };
    stop(battle, pokemon, SwitchCause::ExitAtEnd, None)?;
    Ok(true)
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
