//! Sending a Pokémon onto the field: the one in its place leaves, it comes in, and the
//! log says so. Showdown's `switchIn`, for a switch the player chose, a Pokémon replacing
//! one that fainted or that a move such as U-turn switched out (`self_switch.rs`), one
//! dragged in by a move such as Roar (`drag.rs`), and the leads at the start of the
//! battle. What happens once it's in is `switch_in.rs`.
//!
//! A Pokémon leaving loses everything that lasts only while it's on the field: its stat
//! changes, its volatile conditions, any ability it was given and the move it last used.
//! It keeps its HP, PP, status and item. Baton Pass passes its stat changes and most of
//! its conditions on to the Pokémon coming in, and Shed Tail its substitute. The one coming in takes its place in the
//! side's lineup, which is the order the player's request shows, so choices to switch
//! afterwards refer to the new order, as in Showdown.
//!
//! Before a chosen switch, Showdown gives Pursuit its chance and checks for waiting
//! effects (`Update`). Champions has no Pursuit, but the check is a moment, counted so
//! that later rolls are named as the harness names them.
//!
//! Showdown also works out whether to reveal Natural Cure when a Pokémon with a status
//! switches out in doubles, which can write a line. That isn't supported yet, so a switch
//! that could need it stops the step.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::self_switch;
use crate::{
    Arg, Effect, HpInfo, LineKind, MoveId, PokemonId, Position, Slot, StepError, Tag, speed,
};

/// A switch chosen for this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SwitchAction {
    /// The Pokémon leaving.
    pub user: PokemonId,
    /// The Pokémon coming in.
    pub target: PokemonId,
}

/// Switches a Pokémon on the field for one that isn't, as the player chose, up to the
/// point where the effects of its coming in are run.
pub(crate) fn switch(battle: &mut Battle<'_>, action: SwitchAction) -> Result<(), StepError> {
    let SwitchAction { user, target } = action;
    let position = battle
        .state
        .position(user)
        .expect("a Pokémon chosen to switch is on the field");
    if battle.state.pokemon(user).status().is_some() && natural_cure_could_show(battle, user) {
        return Err(StepError::Unported(Cow::Borrowed(
            "revealing Natural Cure when a Pokémon with a status switches out",
        )));
    }
    // Pursuit's chance, then the check for waiting effects after it.
    battle.check_waiting()?;
    battle.state.pokemon_mut(user).leave_field();
    take_place(battle, target, position);
    come_in(battle, target, Entry::Switch);
    Ok(())
}

/// Brings a Pokémon in to replace one that fainted, or one that `source`, a move such as
/// U-turn, switched out. Nothing happens to a fainted one but losing its status, which
/// Showdown empties then. One switched out loses what lasts only on the field, and the
/// line for the one coming in names the move. Baton Pass and Shed Tail pass things on
/// to the one coming in first (`conditions/lifecycle.rs`). Pursuit has had its chance
/// already.
pub(crate) fn replace(battle: &mut Battle<'_>, action: SwitchAction, source: Option<MoveId>) {
    let SwitchAction { user, target } = action;
    let position = battle
        .state
        .position(user)
        .expect("a Pokémon to replace is on the field");
    if battle.state.pokemon(user).hp() > 0 {
        if let Some(passed) = source.and_then(|source| self_switch::passes(battle, source)) {
            battle.copy_volatiles(user, target, passed);
        }
        battle.state.pokemon_mut(user).leave_field();
    } else {
        battle.state.pokemon_mut(user).clear_fainted_status();
    }
    take_place(battle, target, position);
    let entry = source.map_or(Entry::Switch, Entry::SwitchedOutBy);
    come_in(battle, target, entry);
}

/// Drags a Pokémon in to take the place of one a move forced out, as Showdown's `dragIn`.
/// Showdown gives Pursuit no chance, and doesn't check for waiting effects.
pub(crate) fn drag(battle: &mut Battle<'_>, action: SwitchAction) {
    let SwitchAction { user, target } = action;
    let position = battle
        .state
        .position(user)
        .expect("a Pokémon forced out is on the field");
    battle.state.pokemon_mut(user).leave_field();
    take_place(battle, target, position);
    come_in(battle, target, Entry::Drag);
}

/// How a Pokémon comes onto the field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    /// Sent out by its player.
    Switch,
    /// Sent out by its player for one that a move such as U-turn switched out.
    SwitchedOutBy(MoveId),
    /// Dragged in by a move. Showdown runs its switch-in effects straight away rather than
    /// queueing them, so its Speed isn't recorded.
    Drag,
}

/// Puts a Pokémon in a position in its side's lineup, swapping places with whoever was
/// there.
fn take_place(battle: &mut Battle<'_>, id: PokemonId, position: Position) {
    let lineup = &mut battle.state.side_mut(id.side).lineup;
    let from = lineup
        .iter()
        .position(|&index| index == id.index)
        .expect("it was brought");
    let to = match position.slot {
        Slot::A => 0,
        Slot::B => 1,
    };
    lineup.swap(from, to);
}

/// Writes the line for a Pokémon that has just come onto the field, and records its
/// Speed, as Showdown does when it queues what happens next, unless it was dragged in.
/// Its ability's and item's states are made anew, and numbered (`numbering.rs`), and
/// toxic poison counts from the start again.
pub(crate) fn come_in(battle: &mut Battle<'_>, id: PokemonId, entry: Entry) {
    battle.state.pokemon_mut(id).enter_field();
    battle.number_coming_in(id);
    // Showdown does this as it runs `SwitchIn`, saying nothing, so when can't matter.
    battle.restart_toxic(id);
    let pokemon = battle.state.pokemon(id);
    let hp = HpInfo {
        hp: pokemon.hp(),
        max_hp: pokemon.stats().hp,
        status: pokemon.status(),
    };
    let shown = battle.pokemon_ref(id);
    let mut args = vec![Arg::Pokemon(shown), Arg::Details(shown), Arg::Hp(hp)];
    if let Entry::SwitchedOutBy(id) = entry {
        args.push(Arg::Tag(
            Tag::From,
            Some(Box::new(Arg::Effect(Effect::Move(id)))),
        ));
    }
    let kind = match entry {
        Entry::Switch | Entry::SwitchedOutBy(_) => LineKind::Switch,
        Entry::Drag => LineKind::Drag,
    };
    battle.add_with_hp(id, kind, args);
    if entry == Entry::Drag {
        return;
    }
    let speed = speed::action_speed(&battle.state, id);
    battle.state.pokemon_mut(id).set_recorded_speed(speed);
}

/// Whether Showdown's check for Natural Cure, run when a Pokémon with a status switches
/// out, could find something to say: another Pokémon on its side, or itself, with a
/// status and a species that may have Natural Cure among other abilities.
fn natural_cure_could_show(battle: &Battle<'_>, leaving: PokemonId) -> bool {
    battle
        .state
        .active()
        .into_iter()
        .filter(|(_, id)| id.side == leaving.side)
        .any(|(_, id)| {
            let pokemon = battle.state.pokemon(id);
            let abilities = &battle.patch.pokedex[pokemon.species().data_id()].abilities;
            let may_have = [
                Some(&abilities.first),
                abilities.second.as_ref(),
                abilities.hidden.as_ref(),
                abilities.special.as_ref(),
            ]
            .into_iter()
            .flatten()
            .any(|name| name == "Natural Cure");
            let others = abilities.second.is_some() || abilities.hidden.is_some();
            pokemon.status().is_some() && may_have && others
        })
}
