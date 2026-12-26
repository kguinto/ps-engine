//! Not an ability: what the abilities that keep some moves off their holder share, such
//! as Soundproof against sound moves and Good as Gold against status moves. Each is the
//! ability's `onTryHit`, before type immunity (`try_hit.rs`), which says the holder is
//! immune and stops the move there with Showdown's `null`, so the move isn't said to
//! fail at it. Mold Breaker's moves ignore them all, as they're breakable
//! (`broken_abilities.rs`).

use crate::battle::Battle;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId};

/// Says that the ability named `id` makes `holder` immune to the move,
/// `-immune|p2a: Kommo-o|[from] ability: Soundproof`, and gives `false`: the move goes
/// no further at it.
pub(super) fn keep_off(battle: &mut Battle<'_>, holder: PokemonId, id: &str) -> bool {
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    let args = vec![battle.pokemon_arg(holder), Arg::from_effect(ability)];
    battle.add(LineKind::Immune, args);
    false
}
