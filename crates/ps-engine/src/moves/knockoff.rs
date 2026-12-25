//! Knock Off: half as strong again against a target holding an item that can be taken
//! from it, and once it has hurt the target, it knocks that item off.
//!
//! Its own `onBasePower`, sorted with the user's other handlers in the `BasePower` event
//! (`damage/base_power.rs`), asks only the item itself whether it would go
//! ([`Battle::item_lets_go`], Showdown's `singleEvent('TakeItem')`), as a Mega Stone
//! won't from a Pokémon that could Mega Evolve with it. The target's Sticky Hold isn't
//! asked there, so it doesn't stop the boost.
//!
//! Its `onAfterHit` runs once the hit's `DamagingHit` handlers have (`one_hit.rs`), for
//! each target the hit did damage to, even 0, but not one behind a substitute. It takes
//! the item with the target itself as the taker, as Showdown's `takeItem()` with no
//! source does (`item_transfer.rs`), so the target's effects are asked: Sticky Hold
//! keeps it while its holder has HP left (`effects/abilities/stickyhold.rs` knows the
//! move by the active move), a Mega Stone stays with a Pokémon that could Mega Evolve
//! with it, and Unburden starts. If the item goes, it says so:
//! `-enditem|p2a: Snorlax|Leftovers|[from] move: Knock Off|[of] p1a: Weavile`. Champions
//! runs `AfterHit` even when the user has fainted, as from Rocky Helmet.

use super::AttackHooks;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{BasePower, Hooks};
use crate::item_transfer::Taken;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError};

/// What it does beyond its data: its `onAfterHit`.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    after_hit: Some(knock_off),
    ..AttackHooks::NONE
};

/// Its own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| {
            let Some(item) = battle.state.pokemon(hit.target).item() else {
                return Ok(None);
            };
            let goes = battle.item_lets_go(item, hit.target, hit.target)?;
            Ok(goes.then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};

/// Whether a move is Knock Off, which Sticky Hold refuses even when the holder itself
/// is the taker, as Showdown's checks `activeMove.id`.
pub(crate) fn is(id: MoveId) -> bool {
    id.as_str() == "knockoff"
}

fn knock_off(battle: &mut Battle<'_>, user: PokemonId, target: PokemonId) -> Result<(), StepError> {
    let Taken::Took(item) = battle.take_item(target, target)? else {
        return Ok(());
    };
    let knock_off = MoveId::new("knockoff").expect("a move");
    let args = vec![
        battle.pokemon_arg(target),
        Arg::Effect(Effect::Item(item)),
        Arg::from_effect(Effect::Move(knock_off)),
        Arg::of(battle.pokemon_arg(user)),
    ];
    battle.add(LineKind::EndItem, args);
    Ok(())
}
