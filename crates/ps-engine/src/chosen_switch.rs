//! The checks on one slot's chosen switch, shared by a turn's choices (`turn_choice.rs`)
//! and a switch request's (`replacement_choice.rs`), which read the rest of each side's
//! choice.
//!
//! A switch is refused as invalid if there's no Pokémon in that place, it's already on
//! the field, it has fainted, or the side's other slot chose it too. Then, for a switch
//! chosen for a turn, if the Pokémon switching out is trapped (`options.rs`), it's
//! refused as unavailable or invalid, by whether the refusal shows its player something
//! new (`reveal.rs`).

use crate::battle::Battle;
use crate::pokemon::Trapping;
use crate::reveal;
use crate::{PokemonId, Position, StepError};

/// The Pokémon a slot chose to switch to, by its place in the side's lineup.
pub(crate) fn read_switch(
    battle: &Battle<'_>,
    position: Position,
    place: u8,
    switching_in: &[u8],
) -> Result<PokemonId, StepError> {
    let invalid = |why: String| StepError::InvalidChoice(format!("{position}: {why}"));
    let lineup = battle.state.side(position.side).lineup();
    let Some(&index) = lineup.get(usize::from(place)) else {
        return Err(invalid(format!(
            "there's no Pokémon in place {} to switch to",
            place + 1
        )));
    };
    if usize::from(place) < battle.state.game_type().active_per_side() {
        return Err(invalid(
            "it can't switch to a Pokémon on the field".to_owned(),
        ));
    }
    if switching_in.contains(&place) {
        return Err(invalid(format!(
            "the Pokémon in place {} can only switch in once",
            place + 1
        )));
    }
    let target = PokemonId {
        side: position.side,
        index,
    };
    if battle.state.pokemon(target).hp() == 0 {
        return Err(invalid("it can't switch to a fainted Pokémon".to_owned()));
    }
    Ok(target)
}

/// Refuses a switch out of a position whose Pokémon is trapped. Only a switch chosen for
/// a turn can be: replacing a Pokémon that fainted never is, as in Showdown.
pub(crate) fn refuse_if_trapped(battle: &Battle<'_>, position: Position) -> Result<(), StepError> {
    let user = battle.state.at(position).expect("it's on the field");
    if battle.state.pokemon(user).trapped != Trapping::No {
        let why = format!("{position}: it's trapped");
        return Err(reveal::refuse_trapped(&battle.state, position, why));
    }
    Ok(())
}
