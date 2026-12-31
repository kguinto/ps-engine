//! What a Pokémon on the field can choose: its options, as the request shows them and as
//! a choice is checked against them. This is the one module that works them out; the
//! request (`ask.rs`) only shows them, and the check of a turn's choices
//! (`turn_choice.rs`) only checks a choice against them and makes the action, so what a
//! Pokémon is offered and what it can choose can't drift apart.
//!
//! The options come from three things, each in one place behind this interface:
//!
//! - **The lock** ([`locked_move`], `lock.rs`): what a Pokémon is locked into, such as
//!   recharging or striking with a two-turn move, from the state alone. A locked
//!   Pokémon is offered only that, can't Mega Evolve, and is told it's trapped, with
//!   nothing hidden. Using the move it's locked into asks too (`use_move.rs`).
//! - **The start of the turn** ([`disable`] and [`trap`], `restrictions.rs`): which
//!   moves are disabled and whether the Pokémon is trapped, worked out as the turn
//!   starts (`next_turn.rs` calls them in Showdown's `endTurn` order) and kept in the
//!   state, as Showdown keeps `moveSlot.disabled` and `pokemon.trapped`.
//! - **The options** ([`offered`], `offered.rs`): what the request shows, read from the
//!   state alone, with what refused choices have shown since (`reveal.rs`).
//!
//! A Pokémon that can Mega Evolve is offered it, unless it's offered only Struggle or is
//! locked, as Showdown leaves it out when a Pokémon is locked into a move.
//!
//! A choice is checked against [`offered`] as a step reads it (`turn_choice.rs`), which
//! [`check_choice`](crate::check_choice) runs alone. Nothing lists every choice the options
//! allow: a caller builds them from the request, and checks each.

mod lock;
mod offered;
mod restrictions;

pub(crate) use lock::locked_move;
pub(crate) use offered::offered;
pub(crate) use restrictions::{disable, trap};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::Battle;
    use crate::conditions::{MustRecharge, Volatile};
    use crate::pokemon::Trapping;
    use crate::{Locked, MoveId, PokemonId, Position, Rolls, SideId, Slot, sample_battle};

    const HOLDER: PokemonId = PokemonId {
        side: SideId::P1,
        index: 0,
    };

    fn holder_position() -> Position {
        Position::new(SideId::P1, Slot::A)
    }

    #[test]
    fn a_free_pokemon_is_offered_its_moves() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        trap(&mut battle, HOLDER).expect("works out trapping");
        assert_eq!(battle.state.pokemon(HOLDER).trapped, Trapping::No);
        let options = offered(&battle.state, holder_position(), HOLDER);
        let moves: Vec<MoveId> = options.moves.iter().map(|option| option.id).collect();
        assert_eq!(moves, [MoveId::new("nastyplot").expect("a move")]);
        assert_eq!(options.locked, None);
        assert!(!options.trapped);
    }

    #[test]
    fn a_locked_pokemon_is_offered_only_its_lock_and_is_trapped_openly() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        battle.start_volatile(HOLDER, Volatile::MustRecharge(MustRecharge {}), None);
        trap(&mut battle, HOLDER).expect("works out trapping");
        assert_eq!(battle.state.pokemon(HOLDER).trapped, Trapping::Openly);
        let options = offered(&battle.state, holder_position(), HOLDER);
        assert_eq!(options.locked, Some(Locked::Recharge));
        assert!(options.moves.is_empty());
        assert!(options.trapped);
        assert!(!options.can_mega);
        assert!(!options.maybe_trapped && !options.maybe_disabled && !options.maybe_locked);
    }
}
