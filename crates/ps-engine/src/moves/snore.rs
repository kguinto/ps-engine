//! Snore: an attack that can be used only while its user is asleep, with a chance to
//! make its target flinch from its data.
//!
//! Its data marks it `sleepUsable`, so sleep says `cant|p1a: Snorlax|slp` and lets it
//! go on (`conditions/sleep.rs`). Its `onTry` then fails it loudly, `-fail|p1a: Snorlax`
//! and `[still]`, if its user isn't asleep (`move_checks.rs`). Showdown's check also
//! passes for Comatose, which no Champions Pokémon has.

use super::AttackHooks;
use crate::StatusId;
use crate::status_guards::Refusal;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| {
        let asleep = battle.state.pokemon(user).status() == Some(StatusId::Slp);
        (!asleep).then_some(Refusal::Loud)
    }),
    ..AttackHooks::NONE
};
