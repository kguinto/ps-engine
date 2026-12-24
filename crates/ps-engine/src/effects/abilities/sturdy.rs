//! Sturdy: its holder survives a hit that would knock it out from full HP with 1 HP
//! left, and one-hit knockout moves don't affect it.
//!
//! The hit is cut to leave 1 HP, after `-ability|…|Sturdy`, as Showdown's `onDamage` at
//! priority -30 (`changes.rs`). A one-hit knockout move is stopped before its type is
//! checked, with `-immune … [from] ability: Sturdy` (`hit_steps.rs`). Mold Breaker would
//! ignore it, but isn't ported.

use crate::effects::{Damage, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(|battle, holder, usable, user| {
        if holder == user || usable.data.ohko.is_none() {
            return Ok(true);
        }
        let from = Arg::Effect(sturdy());
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Tag(Tag::From, Some(Box::new(from))),
        ];
        battle.add(LineKind::Immune, args);
        Ok(false)
    }),
    damage: Some(Damage {
        priority: -30,
        run: |battle, holder, amount, cause| {
            let pokemon = battle.state.pokemon(holder);
            let (hp, max) = (pokemon.hp(), pokemon.stats().hp);
            // Only a move's hit, or a confused Pokémon hurting itself.
            if !crate::changes::by_move(cause) || hp != max || amount < u32::from(hp) {
                return Ok(Some(amount));
            }
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(sturdy()),
            ];
            battle.add(LineKind::Ability, args);
            Ok(Some(u32::from(hp) - 1))
        },
    }),
    ..Hooks::NONE
};

fn sturdy() -> Effect {
    Effect::Ability(AbilityId::new("sturdy").expect("an ability"))
}
