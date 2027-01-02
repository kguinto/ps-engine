//! Reflect Type: its user's types become its target's.
//!
//! Its `onHit` takes the target's types without any added type, as Showdown lists them,
//! leaving out `???`. If none are left, as after Burn Up took a Fire type's only type,
//! the user becomes Normal if the target has an added type, and the move fails, `-fail`
//! at the user with `[still]`, if it hasn't. Otherwise it says so first, without naming
//! the types: `-start|p1a: Porygon2|typechange|[from] move: Reflect Type|[of] p2a:
//! Snorlax`. Then it sets the user's types to those (`set_type.rs`), and gives it the
//! target's added type too, or takes away its own. Unless it copied its partner's
//! types, and its partner's were known, its foes don't know its types now, and are still
//! shown the ones they were last shown, until the next turn starts (`pokemon_types.rs`).
//! Showdown's refusals for Arceus, Silvally and a Terastallized user can't come up in
//! Champions.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::pokemon_types::{PokemonType, TypeChange};
use crate::{Arg, Effect, LineKind, MoveId, TypeName};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let copied = battle.state.pokemon(target);
        let added = copied.type_change().added;
        let copied_unknown = copied.type_change().unknown;
        let mut types: Vec<PokemonType> = copied
            .listed_types(false)
            .into_iter()
            .filter(|&kind| kind != PokemonType::Typeless)
            .collect();
        if types.is_empty() {
            if added.is_none() {
                return Ok(HitOutcome::Failed);
            }
            types.push(PokemonType::Typed(TypeName::Normal));
        }
        let effect = Effect::Move(MoveId::new("reflecttype").expect("a move"));
        let args = vec![
            battle.pokemon_arg(user),
            Arg::Text("typechange".into()),
            Arg::from_effect(effect),
            Arg::of(battle.pokemon_arg(target)),
        ];
        battle.add(LineKind::VolatileStart, args);
        // Its foes are shown its new types only if it copied its partner's, and they
        // knew those.
        let unknown = target.side != user.side || copied_unknown;
        let user_types = battle.state.pokemon(user);
        let apparent = unknown.then(|| {
            user_types
                .type_change()
                .apparent
                .clone()
                .unwrap_or_else(|| user_types.listed_types(false))
        });
        let change = TypeChange {
            set: Some(types),
            added,
            apparent,
            unknown,
        };
        battle.write_type_change(user, change);
        Ok(HitOutcome::Did)
    },
};
