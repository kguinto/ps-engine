//! Sturdy: its holder survives a hit that would knock it out from full HP with 1 HP
//! left, and one-hit knockout moves don't affect it.
//!
//! The hit is cut to leave 1 HP, after `-ability|…|Sturdy`, as Showdown's `onDamage` at
//! priority -30 (`hp_loss.rs`). A one-hit knockout move is stopped before its type is
//! checked, with `-immune … [from] ability: Sturdy` (`try_hit.rs`). Mold Breaker would
//! ignore it, but isn't ported.

use crate::effects::{Damage, Hooks};
use crate::try_hit::TryHit;
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            if at.target == at.user || at.usable.data.ohko.is_none() {
                return Ok(true);
            }
            let from = Arg::Effect(sturdy());
            let args = vec![battle.pokemon_arg(at.target), Arg::from_arg(from)];
            battle.add(LineKind::Immune, args);
            Ok(false)
        },
    }),
    damage: Some(Damage {
        priority: -30,
        run: |battle, holder, amount, cause, _| {
            let pokemon = battle.state.pokemon(holder);
            let (hp, max) = (pokemon.hp(), pokemon.stats().hp);
            // Only a move's hit, or a confused Pokémon hurting itself.
            if !crate::hp_loss::by_move(cause) || hp != max || amount < u32::from(hp) {
                return Ok(Some(amount));
            }
            let args = vec![battle.pokemon_arg(holder), Arg::Effect(sturdy())];
            battle.add(LineKind::Ability, args);
            Ok(Some(u32::from(hp) - 1))
        },
    }),
    ..Hooks::NONE
};

fn sturdy() -> Effect {
    Effect::Ability(AbilityId::new("sturdy").expect("an ability"))
}
