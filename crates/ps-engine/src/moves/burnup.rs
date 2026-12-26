//! Burn Up and Double Shock: attacks that only a Pokémon of their type can use, and that
//! take that type away from it.
//!
//! The move's own `onTryMove` (`use_move.rs`) stops it, once its `move` line is written,
//! if the user isn't of its type (Fire for Burn Up, Electric for Double Shock), an added
//! type included: `-fail|p1a: Arcanine|move: Burn Up`, with `[still]` on the `move`
//! line. Once a hit is done, the code of its `self` effect (`self.onHit`, run with the
//! user's other changes, `side_effects.rs`) sets the user's types to the ones it has
//! without an added type, with `???` in place of that type (`set_type.rs`), which also
//! takes away the added type, and says what they are now:
//! `-start|p1a: Arcanine|typechange|???|[from] move: Burn Up`. Showdown runs it after
//! each hit, so a hit that misses or affects nobody doesn't.

use super::AttackHooks;
use crate::battle::Battle;
use crate::pokemon_types::PokemonType;
use crate::{Arg, Effect, LineKind, MoveId, MoveResult, PokemonId, StepError, Tag, TypeName};

pub(super) const BURN_UP: AttackHooks = AttackHooks {
    try_move: Some(|battle, user, usable, _, _| {
        own_type_only(battle, user, usable.id, TypeName::Fire)
    }),
    self_hit: Some(|battle, user| lose_type(battle, user, "burnup", TypeName::Fire)),
    ..AttackHooks::NONE
};

pub(super) const DOUBLE_SHOCK: AttackHooks = AttackHooks {
    try_move: Some(|battle, user, usable, _, _| {
        own_type_only(battle, user, usable.id, TypeName::Electric)
    }),
    self_hit: Some(|battle, user| lose_type(battle, user, "doubleshock", TypeName::Electric)),
    ..AttackHooks::NONE
};

/// The move's `onTryMove`: it goes on only if its user is of its type.
fn own_type_only(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: TypeName,
) -> Result<Option<MoveResult>, StepError> {
    if battle.state.pokemon(user).types().contains(&kind) {
        return Ok(None);
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::KindedEffect(Effect::Move(id)),
    ];
    battle.add(LineKind::Fail, args);
    battle.attr_last_move(Tag::Still, None)?;
    // Showdown's `null`.
    Ok(Some(MoveResult::Skipped))
}

/// The `self` effect's `onHit`: the user loses the move's type.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn lose_type(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: &str,
    kind: TypeName,
) -> Result<(), StepError> {
    let types = battle
        .state
        .pokemon(user)
        .listed_types(false)
        .into_iter()
        .map(|listed| {
            if listed == PokemonType::Typed(kind) {
                PokemonType::Typeless
            } else {
                listed
            }
        })
        .collect();
    battle.set_type(user, types);
    let effect = Effect::Move(MoveId::new(id).expect("a move"));
    battle.say_types(user, Some(effect));
    Ok(())
}
