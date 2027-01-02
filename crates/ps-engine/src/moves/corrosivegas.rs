//! Corrosive Gas: destroys the item of everyone next to its user, foe or ally.
//!
//! Its `onHit` runs for each target the move reached (`status_move.rs`), so not one
//! behind a substitute, where the move fails first. It takes the target's item for the
//! user (`item_transfer.rs`), so the target's effects are asked: Sticky Hold keeps it
//! while its holder has HP left, saying so, a Mega Stone stays with a Pokémon that could
//! Mega Evolve with it, and Unburden starts. If the item goes, it says
//! `-enditem|p2a: Snorlax|Metronome|[from] move: Corrosive Gas|[of] p1a: Gengar`;
//! otherwise, with no item or one that stayed, `-fail|p2b: Snorlax|move: Corrosive Gas`.
//! Either way the move worked as far as Showdown is concerned, so there's no `[still]`.

use super::MoveHooks;
use crate::battle::Battle;
use crate::item_transfer::Taken;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: corrode,
};

fn corrode(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
) -> Result<HitOutcome, StepError> {
    let corrosive_gas = Effect::Move(MoveId::new("corrosivegas").expect("a move"));
    let (kind, args) = if let Taken::Took(item) = battle.take_item(target, user)? {
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(Effect::Item(item)),
            Arg::from_effect(corrosive_gas),
            Arg::of(battle.pokemon_arg(user)),
        ];
        (LineKind::EndItem, args)
    } else {
        let args = vec![battle.pokemon_arg(target), Arg::Effect(corrosive_gas)];
        (LineKind::Fail, args)
    };
    battle.add(kind, args);
    Ok(HitOutcome::Did)
}
