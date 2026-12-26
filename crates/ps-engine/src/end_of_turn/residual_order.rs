//! The order of one step of the end of the turn: Showdown's `speedSort` of the handlers
//! its `fieldEvent('Residual')` collects.
//!
//! Showdown collects and sorts every handler once, as the end of the turn starts, so each
//! goes by its holder's Speed then, even if the holder faints or changes forme before its
//! step, as a Pokémon knocked out by poison goes back to its base Speed. So the recorded
//! speeds are taken once, as the effects are gathered ([`Speeds`]), and each step is
//! ordered by those. Where Showdown sorts every step at once, the engine sorts each step
//! when it reaches it, with that step's own roll for ties; the steps themselves are in a
//! fixed order, so the result is the same.

use super::Waiting;
use crate::battle::Battle;
use crate::conditions::At;
use crate::speed::{Precedence, Ranked};
use crate::trace::tied_groups;
use crate::{BattleState, PokemonId, Position, RollId, Slot, StepError};

/// The recorded speed of each Pokémon on the field as the end of the turn starts.
pub(super) struct Speeds(Vec<(PokemonId, i32)>);

impl Speeds {
    /// Takes the recorded speeds of the Pokémon on the field.
    pub(super) fn take(state: &BattleState) -> Self {
        Self(
            state
                .active()
                .into_iter()
                .map(|(_, id)| (id, state.pokemon(id).recorded_speed()))
                .collect(),
        )
    }

    /// A Pokémon's recorded speed as the end of the turn started, or its recorded speed
    /// now if it wasn't on the field then.
    fn of(&self, state: &BattleState, pokemon: PokemonId) -> i32 {
        self.0.iter().find(|(id, _)| *id == pokemon).map_or_else(
            || state.pokemon(pokemon).recorded_speed(),
            |&(_, speed)| speed,
        )
    }
}

/// One step's effects in order. Effects and conditions of Pokémon and conditions on slots
/// go by the recorded speed of the Pokémon there, then by kind, and conditions on a side
/// as if it had a Speed of 0, with ties settled by the step's roll. The field's
/// conditions are alone in their steps, or in order of their sub-orders (Trick Room's 1,
/// then the terrain's 7), and the conditions on a Pokémon that run out do nothing else,
/// so their order doesn't matter.
///
/// This is Showdown's `fieldEvent('Residual')`, which collects and sorts these handlers
/// itself with `speedSort`, step by step, rather than through `runEvent`, so it isn't
/// the event runner's to sort.
pub(super) fn order(
    battle: &mut Battle<'_>,
    speeds: &Speeds,
    here: Vec<Waiting>,
    name: RollId,
) -> Result<Vec<Waiting>, StepError> {
    let (mut keyed, mut fixed): (Vec<Waiting>, Vec<Waiting>) = here
        .into_iter()
        .partition(|w| key(&battle.state, speeds, w).is_some());
    fixed.sort_by_key(|w| match w {
        Waiting::Condition { residual, .. } => residual.sub_order,
        _ => u8::MAX,
    });
    trace_lasting_ties(battle, speeds, &fixed, name);
    if keyed.len() < 2 {
        return Ok(fixed.into_iter().chain(keyed).collect());
    }
    // A holder with two effects here is in the order twice: its lower kind first.
    keyed.sort_by_key(|w| key(&battle.state, speeds, w).map(|ranked| ranked.precedence.sub_order));
    let keys = keyed
        .iter()
        .filter_map(|w| key(&battle.state, speeds, w))
        .collect();
    let lasting: Vec<Position> = fixed
        .iter()
        .filter_map(|w| match *w {
            Waiting::Lasting { holder, .. } => battle.state.position(holder),
            _ => None,
        })
        .collect();
    let order = battle.speed_sort_effects(keys, &lasting, name)?;
    let mut sorted = fixed;
    sorted.extend(order.into_iter().map(|i| keyed[i]));
    Ok(sorted)
}

/// Where an effect goes in its step's order, and the position it's ordered by, or `None`
/// if it isn't ordered by Speed.
fn key(state: &BattleState, speeds: &Speeds, waiting: &Waiting) -> Option<Ranked> {
    match *waiting {
        Waiting::Effect {
            holder,
            position,
            effect,
            residual,
        }
        | Waiting::OnPokemon {
            holder,
            position,
            effect,
            residual,
        } => {
            let speed = speeds.of(state, holder);
            let precedence = Precedence::speed(speed).sub_order(residual.sub_order);
            Some(Ranked::new(precedence, position).of(effect))
        }
        // A side has no Speed.
        Waiting::Condition {
            at: At::Side(side, _),
            residual,
            effect,
        } => {
            let precedence = Precedence::speed(0).sub_order(residual.sub_order);
            Some(Ranked::new(precedence, Position::new(side, Slot::A)).of(effect))
        }
        Waiting::Condition {
            at: At::Volatile(holder, _),
            residual,
            effect,
        } => {
            let speed = speeds.of(state, holder);
            let precedence = Precedence::speed(speed).sub_order(residual.sub_order);
            let position = state.position(holder)?;
            Some(Ranked::new(precedence, position).of(effect))
        }
        // Showdown finds a slot's conditions through the Pokémon in it.
        Waiting::Condition {
            at: At::Slot(position, _),
            residual,
            effect,
        } => {
            let speed = state.at(position).map_or(0, |id| speeds.of(state, id));
            let precedence = Precedence::speed(speed).sub_order(residual.sub_order);
            Some(Ranked::new(precedence, position).of(effect))
        }
        _ => None,
    }
}

/// Records the ties between conditions that run out, by their holders' recorded speed as
/// the end of the turn started. Showdown shuffles them, but they do nothing else, so the
/// engine doesn't roll.
fn trace_lasting_ties(battle: &mut Battle<'_>, speeds: &Speeds, fixed: &[Waiting], name: RollId) {
    if !battle.tracing() {
        return;
    }
    let mut lasting: Vec<(i32, Position)> = fixed
        .iter()
        .filter_map(|w| match *w {
            Waiting::Lasting { holder, .. } => Some((
                speeds.of(&battle.state, holder),
                battle.state.position(holder)?,
            )),
            _ => None,
        })
        .collect();
    lasting.sort_by_key(|(speed, position)| (-speed, *position));
    battle.trace_tie(name, &tied_groups(&lasting), false);
}
