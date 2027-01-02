//! Heal Bell: cures every Pokémon on its user's team of its status, on the field or not.
//!
//! It's aimed at its user's team (`allyTeam`), which Showdown hits as it does a side,
//! with no check of each target (`status_move.rs`). Its code, Showdown's `onHit`, says
//! `-activate|p1a: Chimecho|move: Heal Bell`, then goes through the team in the order
//! it entered with, curing each Pokémon with HP left of its status:
//! `-curestatus|p1: Snorlax|brn|[msg]`, naming one not on the field by its side alone.
//! An ally other than the user that's on the field and has Soundproof or Good as Gold
//! isn't cured, saying `-immune|p1b: Snorlax|[from] ability: Soundproof`, unless the
//! user's move ignores abilities, as with Mold Breaker. A Pokémon off the field has no
//! ability to Showdown. If it cured nobody, the move fails, `-fail`.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let effect = Effect::Move(MoveId::new("healbell").expect("a move"));
        battle.add_activate(user, Arg::Effect(effect));
        let team = u8::try_from(battle.state.side(user.side).pokemon().len())
            .expect("a team has at most six Pokémon");
        let mut cured = false;
        for index in 0..team {
            let ally = PokemonId {
                side: user.side,
                index,
            };
            if ally != user && !battle.suppressing_ability(ally) {
                let ability = battle.state.pokemon(ally).ability();
                if ["soundproof", "goodasgold"]
                    .iter()
                    .any(|id| battle.ability_works(ally, id))
                {
                    let from = Arg::from_effect(Effect::Ability(ability));
                    let args = vec![battle.pokemon_arg(ally), from];
                    battle.add(LineKind::Immune, args);
                    continue;
                }
            }
            cured |= battle.cure_status(ally);
        }
        Ok(HitOutcome::from(cured))
    },
};
