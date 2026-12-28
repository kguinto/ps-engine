//! Two partners swapping places on the field, as Ally Switch makes them: Showdown's
//! `swapPosition`.
//!
//! The log says so, naming the Pokémon that moves from where it was and the slot it
//! moves to, counted from 0: `swap|p1a: Alakazam|1|[from] move: Ally Switch`. The two
//! swap places in the side's lineup, so the side's request lists them in their new
//! order, as Showdown's does, and the trace shows the new lineup. Each takes with it
//! what's its own, such as its conditions, its stat changes and its move still to come
//! this turn; what's on a slot stays there, such as Wish's healing and Future Sight's
//! attack, for whoever is in it now (`conditions/slot.rs`).
//!
//! A move still to come this turn is aimed at a slot, so it goes to whoever is there
//! when it's used. A move that keeps its target, as Snipe Shot does, or any move of a
//! Pokémon with Stalwart, goes to the Pokémon it was aimed at instead, if that's still
//! on the field: Showdown keeps that Pokémon as the move's `originalTarget` when it's
//! chosen, and its `getTarget` aims the move at it. The engine notes it only for moves
//! aimed at a slot that a swap changes, as [`MoveAction::original_target`], which comes
//! to the same.
//!
//! Then Showdown's `Swap` event runs for the partner, then for the Pokémon that moved:
//! Healing Wish's healing waiting on a slot heals one moved into it, as it would one
//! coming in (`moves/healingwish.rs`). No other effect in Champions answers it.

use crate::battle::Battle;
use crate::conditions::HealingWish;
use crate::moves::healingwish;
use crate::use_move::MoveAction;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Position, StepError};

impl Battle<'_> {
    /// Swaps `pokemon` with its partner `partner`, both on the field, as Ally Switch does.
    ///
    /// # Errors
    ///
    /// If Healing Wish's healing fails ([`healingwish::switch_in`]).
    pub(crate) fn swap_position(
        &mut self,
        pokemon: PokemonId,
        partner: PokemonId,
    ) -> Result<(), StepError> {
        let from = self.state.position(pokemon).expect("it's on the field");
        let to = self
            .state
            .position(partner)
            .expect("its partner is on the field");
        let effect = Effect::Move(MoveId::new("allyswitch").expect("a move"));
        let args = vec![
            self.pokemon_arg(pokemon),
            Arg::Number(i32::try_from(to.slot.index()).expect("a slot is 0 or 1")),
            Arg::from_effect(effect),
        ];
        self.add(LineKind::Swap, args);
        for (action, _) in &mut self.queue {
            if action.original_target.is_none() {
                action.original_target = match action.target {
                    Some(at) if at == from => Some(pokemon),
                    Some(at) if at == to => Some(partner),
                    _ => None,
                };
            }
        }
        let mut lineup = self.state.side(pokemon.side).lineup().to_vec();
        lineup.swap(from.slot.index(), to.slot.index());
        self.write_lineup(pokemon.side, lineup);
        for moved in [partner, pokemon] {
            let slot = self.state.position(moved).expect("it's on the field");
            let waiting = self.state.side(slot.side).slot_conditions(slot.slot);
            if waiting.get::<HealingWish>().is_some() {
                healingwish::switch_in(self, moved)?;
            }
        }
        Ok(())
    }
}

/// The position a move chosen with `action` is aimed at as it's used: the one chosen,
/// unless a swap has moved the Pokémon that was there and the move keeps its target, as
/// Snipe Shot does, or its user has Stalwart or Propeller Tail, as Showdown's `getTarget`
/// asks before anything changes the move. Then it's that Pokémon's new position, if it's
/// still on the field.
pub(crate) fn chosen_target(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    action: &MoveAction,
) -> Option<Position> {
    action
        .original_target
        .filter(|_| keeps_target(battle, user, id))
        .and_then(|original| battle.state.position(original))
        .or(action.target)
}

/// Whether `user`'s move `id` keeps its target as Showdown's `getTarget` asks, before
/// anything changes the move: the move's data says so, as Snipe Shot's does, or its user
/// has Stalwart or Propeller Tail, which `getTarget` asks for by name.
pub(crate) fn keeps_target(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()].tracks_target == Some(true)
        || battle.ability_works(user, "stalwart")
        || battle.ability_works(user, "propellertail")
}
