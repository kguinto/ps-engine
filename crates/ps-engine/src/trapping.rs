//! Who can't switch out this turn, worked out as each turn starts, before the players
//! choose: Showdown's `TrapPokemon` and `MaybeTrapPokemon` events in `endTurn`.
//!
//! Ingrain traps its holder openly, unless it's a Ghost type (`moves/ingrain.rs`), and so
//! do a move such as Mean Look (`conditions/trapped.rs`) and partial trapping while the
//! move's user is on the field (`conditions/partiallytrapped.rs`). A foe's Shadow Tag
//! traps every Pokémon on the field next to it, which in doubles is every foe, unless
//! that Pokémon has Shadow Tag too or is a Ghost type, which can't be trapped. It traps
//! out of sight: the last Pokémon on its side's field is only told it might be trapped
//! until its player tries to switch (`ask.rs`, `reveal.rs`).
//!
//! A foe's Shadow Tag counts only while it hasn't fainted, as Showdown's `foes()` leaves
//! fainted Pokémon out, and a fainted Pokémon isn't trapped.
//!
//! A Pokémon that has to recharge, or is striking with a two-turn move, is trapped too,
//! openly (`recharge.rs`, `two_turn.rs`): Showdown sets that as it makes the request
//! (`getMoveRequestData`), which comes to the same thing.
//!
//! Showdown runs the two events separately, one setting `trapped` and the other
//! `maybeTrapped`, but for Shadow Tag they come to the same thing, so this sets both at
//! once.

use crate::battle::Battle;
use crate::conditions::{partiallytrapped, trapped};
use crate::moves::ingrain;
use crate::pokemon::Trapping;
use crate::recharge;
use crate::two_turn;
use crate::{PokemonId, TypeName};

/// Works out whether a Pokémon on the field is trapped this turn, forgetting whether it
/// was last turn.
pub(crate) fn work_out(battle: &mut Battle<'_>, id: PokemonId) {
    let pokemon = battle.state.pokemon(id);
    let has_shadow_tag =
        |holder: PokemonId| battle.state.pokemon(holder).ability().as_str() == "shadowtag";
    // Showdown's `runTrappingImmunity`: a Ghost type can't be trapped.
    let immune = pokemon.types().contains(&TypeName::Ghost) || has_shadow_tag(id);
    let shadow_tag = pokemon.hp() > 0 && !immune && battle.foes(id).into_iter().any(has_shadow_tag);
    // Showdown's `tryTrap`: a Ghost type can't be trapped.
    let held = pokemon.hp() > 0
        && !pokemon.types().contains(&TypeName::Ghost)
        && (ingrain::has(battle, id)
            || trapped::has(battle, id)
            || partiallytrapped::traps(battle, id));
    let pokemon = battle.state.pokemon(id);
    // Being trapped openly wins over Shadow Tag's hidden trap, whichever comes first.
    let trapped = if recharge::must(pokemon) || two_turn::locked(pokemon).is_some() || held {
        Trapping::Openly
    } else if shadow_tag {
        Trapping::Hidden
    } else {
        Trapping::No
    };
    battle.write_trapped(id, trapped);
    battle.update_unseen(id, |unseen| unseen.maybe_trapped = shadow_tag);
}
