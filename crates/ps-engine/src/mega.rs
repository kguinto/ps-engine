//! Mega Evolution: which Pokémon can, the order Mega Evolutions go in, and what one does.
//! Showdown's `canMegaEvo` and `runMegaEvo`, as Champions changes them.
//!
//! A Pokémon can Mega Evolve if the item it starts the battle with is a Mega Stone for its
//! species, by the species' own name: in Champions a forme of a species doesn't share its
//! base species' Mega Stones. That's settled when the battle is set up (`pokemon.rs`).
//! Only one Pokémon on a side can Mega Evolve in a battle: once one has, none of the others
//! on its side can.
//!
//! A Pokémon Mega Evolves before it moves, when the player chooses a move with `mega`.
//! Mega Evolutions go after switches and before every move, fastest first by Speed when
//! choices are made, and aren't sorted again between them, since Showdown only sorts the
//! queue again before a move. Ties are settled by `t3:start:mega-order`.
//!
//! Mega Evolving changes the Pokémon's forme for the rest of the battle, caused by its
//! Mega Stone (`forme_change.rs`): its species, types, stats and ability become the
//! forme's, and the log says `detailschange`, then `-mega`. Its new ability then starts,
//! as when it comes in, which for Mega Abomasnow's Snow Warning brings snow. Showdown then runs `AfterMega`, where
//! White Herb checks again, and checks for waiting effects (`Update`); both are moments,
//! counted so that later rolls are named as the harness names them.
//!
//! Champions doesn't change it back when it faints, unlike Showdown's other formats: its
//! `formeChange` doesn't set `formeRegression`. Mega Rayquaza, which Mega Evolves without a
//! stone, isn't in Champions: Showdown only allows it in formats with past or future
//! Pokémon.
//!
//! The engine only plays a Mega Evolution whose forme's ability it has ported, and whose
//! forme has the same base HP, as every Mega forme in ps-data does; otherwise Showdown
//! would heal by the difference, which isn't supported. Both are checked before the turn
//! starts.

use std::ops::ControlFlow;

use ps_data::Patch;

use crate::battle::Battle;
use crate::speed::{Precedence, Ranked};
use crate::{
    Effect, FormeLasts, Handler, ItemId, MoveResult, PokemonId, Position, Question, SpeciesId,
    StepError, event_runner, forme_change, speed,
};

/// The forme a species Mega Evolves into with an item, if it's a Mega Stone for it.
pub(crate) fn forme(patch: &Patch, species: &str, item: ItemId) -> Option<SpeciesId> {
    let forme = patch
        .items
        .get(item.as_str())?
        .mega_stone
        .as_ref()?
        .get(species)?;
    SpeciesId::new(&ps_data::to_id(forme))
        .filter(|forme| patch.pokedex.contains_key(forme.data_id()))
}

/// Checks that the engine can play a Pokémon's Mega Evolution, before anything happens in
/// the turn (`forme_change::supported`).
pub(crate) fn usable(battle: &Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    match battle.state.pokemon(user).can_mega_evolve() {
        Some(forme) => forme_change::supported(
            battle,
            user,
            forme,
            Some(stone(battle, forme)),
            FormeLasts::RestOfBattle,
        ),
        None => Ok(()),
    }
}

/// The Mega Stone a Mega forme needs, which is what Showdown passes as the cause of the
/// change of forme.
fn stone(battle: &Battle<'_>, forme: SpeciesId) -> Effect {
    let stone = battle.patch.pokedex[forme.data_id()]
        .required_item
        .as_deref()
        .and_then(|name| ItemId::new(&ps_data::to_id(name)))
        .expect("a Mega forme needs an item");
    Effect::Item(stone)
}

/// The Pokémon that chose to Mega Evolve, in the order they will, as Showdown sorts its
/// queue when choices are made: fastest first, with ties settled by the roll
/// `t3:start:mega-order`.
pub(crate) fn order(
    battle: &mut Battle<'_>,
    users: &[PokemonId],
) -> Result<Vec<PokemonId>, StepError> {
    if users.is_empty() {
        return Ok(Vec::new());
    }
    let name = battle.count_moment(Question::MegaOrder);
    let keyed = users
        .iter()
        .map(|&user| {
            let speed = speed::action_speed(battle, user)?;
            Ok(Ranked::new(
                Precedence::speed(speed),
                position(battle, user),
            ))
        })
        .collect::<Result<_, StepError>>()?;
    let order = battle.speed_sort(keyed, name)?;
    Ok(order
        .into_iter()
        .map(|place| {
            battle
                .state
                .at(place)
                .expect("each Mega Evolving is on the field")
        })
        .collect())
}

/// Mega Evolves a Pokémon, as Showdown's `runMegaEvo`.
pub(crate) fn run(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    let Some(forme) = battle.state.pokemon(user).can_mega_evolve() else {
        return Ok(());
    };
    let stone = stone(battle, forme);
    forme_change::change_forme(battle, user, forme, Some(stone), FormeLasts::RestOfBattle)?;
    // Showdown counts Mega Evolving as a move that worked, for Truant, until the move
    // itself is used (`turn_history.rs`).
    battle.write_move_result(user, MoveResult::Worked);
    let count = battle.state.side(user.side).pokemon().len();
    for index in (0..).take(count) {
        battle.write_can_mega(
            PokemonId {
                side: user.side,
                index,
            },
            None,
        );
    }
    after_mega(battle, user)
}

/// Showdown's `AfterMega` event, run by the event runner: the effects of everyone on the
/// field that haven't fainted that act after anyone Mega Evolves (`onAnyAfterMega`), as
/// White Herb checks again and Mirror Herb copies the raises it noted, each called with
/// its holder and `user`, the Pokémon that Mega Evolved. Nothing in Champions has an
/// `onAfterMega` of its own. Ties are settled by the roll named after the moment, as the
/// harness names it.
fn after_mega(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    let name = battle.count_moment(Question::EffectOrder);
    let mut found = Vec::new();
    for (_, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyAfterMega,
            |hooks| {
                hooks
                    .any_after_mega
                    .map(|hook| (hook.priority, (hook, holder)))
            },
        ));
    }
    battle.run_event(name, found, |battle, handler| {
        let (hook, holder) = handler.hook;
        (hook.run)(battle, holder, user)?;
        Ok(ControlFlow::Continue(()))
    })
}

fn position(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("everyone Mega Evolving is on the field")
}
