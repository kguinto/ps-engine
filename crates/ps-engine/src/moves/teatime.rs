//! Teatime: every Pokémon on the field holding a berry eats it, its user too.
//!
//! It's aimed at the whole field, and its code is the field's `onHitField`. It goes
//! through the Pokémon on the field that haven't fainted, in the order of the field. One
//! out of reach in the middle of a two-turn move, such as Bounce, dodges it, unless No
//! Guard lets it through, written `-miss|p1a: Polteageist|p2a: Noivern` (Showdown's
//! `Invulnerability` event, `invulnerability.rs`). One the move is stopped at as it's
//! about to hit (the `TryHit` event, `try_hit.rs`), asked with the type it's being used
//! with, as Electrify may have changed it, is passed over, as is one that holds no berry.
//! Then it says `-fieldactivate|move: Teatime`. If no one is left, it fails with
//! `-fail|p1a: Polteageist|move: Teatime` and `[still]`, which Showdown doesn't count as
//! a failure (`NOT_FAIL`). Otherwise each left eats what it holds, in the same order,
//! without its effects or its foes' being asked first (Showdown's `eatItem(true)`,
//! [`Battle::force_eat_item`]), so a foe's Unnerve doesn't stop it and Ripen says
//! nothing, though it still doubles a berry's healing.
//!
//! Showdown names the first Pokémon on its user's side with HP left as the source of
//! each eating, as that's where it aims a move at the whole field: so a berry that heals
//! a Pokémon other than that one says so, as `-heal|p2a: Snorlax|…|[from] item: Sitrus
//! Berry|[of] p1a: Polteageist`.
//!
//! [`Battle::force_eat_item`]: crate::battle::Battle::force_eat_item

use super::MoveHooks;
use crate::invulnerability;
use crate::moves::HitOutcome;
use crate::moves::in_use;
use crate::try_hit;
use crate::{Arg, Effect, LineKind, MoveId, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let id = MoveId::new("teatime").expect("a move");
        let teatime = in_use(battle, id)?;
        let active: Vec<_> = battle
            .state
            .active()
            .into_iter()
            .map(|(_, pokemon)| pokemon)
            .filter(|&pokemon| !battle.fainted(pokemon))
            .collect();
        let mut eaters = Vec::new();
        for &pokemon in &active {
            if invulnerability::dodges(battle, id, user, pokemon)? {
                let args = vec![battle.pokemon_arg(user), battle.pokemon_arg(pokemon)];
                battle.add(LineKind::Miss, args);
                continue;
            }
            if try_hit::stops(battle, &teatime, user, pokemon)? {
                continue;
            }
            let berry = battle
                .state
                .pokemon(pokemon)
                .item()
                .is_some_and(|item| battle.patch.items[item.as_str()].is_berry == Some(true));
            if berry {
                eaters.push(pokemon);
            }
        }
        let args = vec![Arg::Effect(Effect::Move(id))];
        battle.add(LineKind::FieldActivate, args);
        if eaters.is_empty() {
            let args = vec![battle.pokemon_arg(user), Arg::Effect(Effect::Move(id))];
            battle.add(LineKind::Fail, args);
            battle.attr_last_move(Tag::Still, None)?;
            return Ok(HitOutcome::Did);
        }
        let source = battle
            .state
            .active()
            .into_iter()
            .map(|(_, pokemon)| pokemon)
            .find(|&pokemon| pokemon.side == user.side && battle.state.pokemon(pokemon).hp() > 0)
            .unwrap_or(user);
        for pokemon in eaters {
            battle.force_eat_item(pokemon, source)?;
        }
        Ok(HitOutcome::Did)
    },
};
