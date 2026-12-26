//! Sending a Pokémon onto the field: the one in its place leaves, it comes in, and the
//! log says so. Showdown's `switchIn`, for a switch the player chose, a Pokémon replacing
//! one that fainted or that a move such as U-turn switched out (`self_switch.rs`), one
//! dragged in by a move such as Roar (`drag.rs`), and the leads at the start of the
//! battle. What happens once it's in is `switch_in.rs`.
//!
//! A Pokémon leaving with HP left, by any kind of switch, first has its effects that act
//! then run (Showdown's `SwitchOut`, `switch_out.rs`), as Regenerator heals it. Then its
//! ability ends, as Cloud Nine's does (`ability_end.rs`). It loses everything that
//! lasts only while it's on the field: its stat changes, its volatile conditions, any
//! ability it was given and the move it last used. It keeps its HP, PP, status and
//! item. Baton Pass passes its stat changes and most of its conditions on to the
//! Pokémon coming in, and Shed Tail its substitute. The one coming in takes its place
//! in the side's lineup, which is the order the player's request shows, so choices to
//! switch afterwards refer to the new order, as in Showdown.
//!
//! Before a chosen switch, Showdown gives Pursuit its chance and checks for waiting
//! effects (`Update`). Champions has no Pursuit, but the check is a moment, counted so
//! that later rolls are named as the harness names them.
//!
//! Champions drops the main games' check for revealing Natural Cure as a Pokémon with a
//! status chooses to switch out in doubles, so nothing is said then.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::self_switch;
use crate::switch_out;
use crate::{Arg, Effect, HpInfo, LineKind, MoveId, PokemonId, StepError, speed};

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
    // Pursuit's chance, then the check for waiting effects after it.
    battle.check_waiting()?;
    switch_out::run(battle, user)?;
    battle.end_ability_called_back(user)?;
    battle.leave_field(user);
    battle.write_switch(target, position);
    come_in(battle, target, Entry::Switch)
}

/// Brings a Pokémon in to replace one that fainted, or one that `source`, a move such as
/// U-turn, switched out. Nothing happens to a fainted one but losing its status, which
/// Showdown empties then. One switched out loses what lasts only on the field, and the
/// line for the one coming in names the move. Baton Pass and Shed Tail pass things on to
/// the one coming in first (`conditions/lifecycle.rs`). Pursuit has had its chance
/// already.
///
/// # Errors
///
/// As [`come_in`].
pub(crate) fn replace(
    battle: &mut Battle<'_>,
    action: SwitchAction,
    source: Option<MoveId>,
) -> Result<(), StepError> {
    let SwitchAction { user, target } = action;
    let position = battle
        .state
        .position(user)
        .expect("a Pokémon to replace is on the field");
    if battle.state.pokemon(user).hp() > 0 {
        switch_out::run(battle, user)?;
        battle.end_ability_called_back(user)?;
        if let Some(passed) = source.and_then(|source| self_switch::passes(battle, source)) {
            battle.copy_volatiles(user, target, passed);
        }
        battle.leave_field(user);
    } else {
        battle.write_marked_fainted(user, false);
    }
    battle.write_switch(target, position);
    let entry = source.map_or(Entry::Switch, Entry::SwitchedOutBy);
    come_in(battle, target, entry)
}

/// Drags a Pokémon in to take the place of one a move forced out, as Showdown's `dragIn`.
/// Showdown gives Pursuit no chance, and doesn't check for waiting effects.
///
/// # Errors
///
/// As [`come_in`].
pub(crate) fn drag(battle: &mut Battle<'_>, action: SwitchAction) -> Result<(), StepError> {
    let SwitchAction { user, target } = action;
    let position = battle
        .state
        .position(user)
        .expect("a Pokémon forced out is on the field");
    switch_out::run(battle, user)?;
    battle.end_ability_called_back(user)?;
    battle.leave_field(user);
    battle.write_switch(target, position);
    come_in(battle, target, Entry::Drag)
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

/// Writes the line for a Pokémon that has just come onto the field, and records its
/// Speed, as Showdown does when it queues what happens next, unless it was dragged in.
/// Its ability's and item's states are made anew, and numbered (`numbering.rs`), and
/// toxic poison counts from the start again. Illusion disguises it before the line
/// (`illusion.rs`).
///
/// # Errors
///
/// If working out its Speed does (`speed.rs`).
pub(crate) fn come_in(
    battle: &mut Battle<'_>,
    id: PokemonId,
    entry: Entry,
) -> Result<(), StepError> {
    battle.write_came_in(id);
    battle.awaiting_switch_in = true;
    battle.number_coming_in(id);
    // Showdown does this as it runs `SwitchIn`, saying nothing, so when can't matter.
    battle.restart_toxic(id);
    battle.disguise_coming_in(id);
    let pokemon = battle.state.pokemon(id);
    let hp = HpInfo {
        hp: pokemon.hp(),
        max_hp: pokemon.stats().hp,
        status: pokemon.status(),
    };
    let shown = battle.pokemon_ref(id);
    let mut args = vec![Arg::Pokemon(shown), Arg::Details(shown), Arg::Hp(hp)];
    if let Entry::SwitchedOutBy(id) = entry {
        args.push(Arg::from_arg(Arg::BareEffect(Effect::Move(id))));
    }
    let kind = match entry {
        Entry::Switch | Entry::SwitchedOutBy(_) => LineKind::Switch,
        Entry::Drag => LineKind::Drag,
    };
    battle.add_with_hp(id, kind, args);
    if entry == Entry::Drag {
        return Ok(());
    }
    let speed = speed::action_speed(battle, id)?;
    battle.write_recorded_speed(id, speed);
    Ok(())
}
