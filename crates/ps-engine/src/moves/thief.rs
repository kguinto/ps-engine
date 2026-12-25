//! Thief, and Covet, whose code is the same but for its lines: once the attack has hurt
//! the target, its user takes the target's item, if it has none of its own.
//!
//! It's the move's `onAfterHit` (`one_hit.rs`), so it runs for each target the hit did
//! damage to, even 0, but not one behind a substitute, and in Champions even when the
//! user has fainted. It does nothing if the user holds an item, or used up a gem for
//! this move (the `gem` condition, `conditions/gem.rs`), which leaves it with none.
//! Otherwise it takes the target's item for the user (`item_transfer.rs`), so the
//! target's effects are asked: Sticky Hold keeps it while its holder has HP left, a Mega
//! Stone stays with a Pokémon that could Mega Evolve with it, and Unburden starts. Then
//! the item itself is asked whether it goes to the user ([`Battle::item_lets_go`]), and
//! the user gets it if it's on the field with HP left. If either says no, the item goes
//! straight back to the target, its state emptied, with nothing said, as Showdown writes
//! it back without `setItem`.
//!
//! The item starts on the user as it would as it came in, so an Air Balloon announces
//! itself first. Then Thief says `-enditem|p2a: Snorlax|Leftovers|[silent]|[from] move:
//! Thief|[of] p1a: Weavile` and `-item|p1a: Weavile|Leftovers|[from] move: Thief|[of]
//! p2a: Snorlax`; Covet says only the second, with `[from] move: Covet`.
//!
//! [`can_steal`] is shared with Magician (`effects/abilities/magician.rs`), which checks
//! the same before it takes an item.

use super::AttackHooks;
use crate::battle::Battle;
use crate::conditions::Gem;
use crate::item_transfer::Taken;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError, Tag};

pub(super) const THIEF: AttackHooks = AttackHooks {
    after_hit: Some(|battle, user, target| steal(battle, user, target, "thief")),
    ..AttackHooks::NONE
};

pub(super) const COVET: AttackHooks = AttackHooks {
    after_hit: Some(|battle, user, target| steal(battle, user, target, "covet")),
    ..AttackHooks::NONE
};

/// Whether a Pokémon could take another's item: only if it holds none and hasn't used
/// up a gem this turn, as Showdown checks `source.item || source.volatiles['gem']`.
pub(crate) fn can_steal(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    let pokemon = battle.state.pokemon(pokemon);
    pokemon.item().is_none() && pokemon.volatiles().get::<Gem>().is_none()
}

fn steal(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
    id: &str,
) -> Result<(), StepError> {
    if !can_steal(battle, user) {
        return Ok(());
    }
    let Taken::Took(item) = battle.take_item(target, user)? else {
        return Ok(());
    };
    if !battle.item_lets_go(item, user, target)? || !battle.set_item(user, item)? {
        battle.put_item_back(target, item);
        return Ok(());
    }
    let cause = Effect::Move(MoveId::new(id).expect("a move"));
    if id == "thief" {
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(Effect::Item(item)),
            Arg::Tag(Tag::Silent, None),
            Arg::from_effect(cause),
            Arg::of(battle.pokemon_arg(user)),
        ];
        battle.add(LineKind::EndItem, args);
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Item(item)),
        Arg::from_effect(cause),
        Arg::of(battle.pokemon_arg(target)),
    ];
    battle.add(LineKind::Item, args);
    Ok(())
}
