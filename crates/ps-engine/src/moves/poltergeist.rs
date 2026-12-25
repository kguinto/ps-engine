//! Poltergeist: attacks with the target's item, so it fails against a target holding
//! none.
//!
//! Its `onTry` runs once its targets are known (`move_checks.rs`): with the target
//! holding no item, the move fails, `-fail|p1a: Gengar` and `[still]`. Its `onTryHit`
//! runs as the hit is about to reach the target, after accuracy but before a substitute
//! can take it (`one_hit.rs`), and names the item:
//! `-activate|p2a: Swalot|move: Poltergeist|Metronome`.

use super::AttackHooks;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, MoveId};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use_against: Some(|battle, _, target| {
        battle
            .state
            .pokemon(target)
            .item()
            .is_none()
            .then_some(Refusal::Loud)
    }),
    try_hit: Some(|battle, _, target| {
        if let Some(item) = battle.state.pokemon(target).item() {
            let args = vec![
                battle.pokemon_arg(target),
                Arg::Effect(Effect::Move(MoveId::new("poltergeist").expect("a move"))),
                Arg::BareEffect(Effect::Item(item)),
            ];
            battle.add(crate::LineKind::Activate, args);
        }
        Ok(())
    }),
    ..AttackHooks::NONE
};
