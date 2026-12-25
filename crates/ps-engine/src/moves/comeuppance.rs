//! Comeuppance and Metal Burst: they hit back at the last foe whose attack hurt their
//! user, for one and a half times the HP it took.
//!
//! The move is chosen with no target. In doubles, Showdown aims it at a foe picked at
//! random (`targets.rs`), but then, as its `onModifyTarget` (from its hook table,
//! `scripted_target.rs`), at whoever is now in the position of the last foe that
//! attacked its user, on any turn (`attacked_by.rs`). If that Pokémon has fainted, it's
//! aimed at a foe picked at random again. It fails (`-fail`) if no foe has attacked its
//! user this turn (its `onTry`). Its damage is the HP that attack's last hit took, times
//! 1.5 and rounded down when it's dealt, or 1 if that was 0; nothing changes it
//! (`damage.rs`). Type immunity and accuracy still apply.

use super::AttackHooks;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::status_guards::Refusal;
use crate::{PokemonId, Position};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| {
        let this_turn = battle
            .last_damaged_by(user)
            .is_some_and(|attacker| attacker.this_turn);
        (!this_turn).then_some(Refusal::Loud)
    }),
    // Showdown's `damage * 1.5 || 1`, cut to a whole number when it's dealt.
    damage: Some(|battle, user, _| {
        battle
            .last_damaged_by(user)
            .map_or(0, |attacker| (attacker.damage * 3 / 2).max(1))
    }),
    ..AttackHooks::NONE
};

/// What either move does at the moments the event runner runs: it aims itself at the
/// last foe that attacked its user (`onModifyTarget`).
pub(crate) const EVENTS: Hooks = Hooks {
    modify_target: Some(modify_target),
    ..Hooks::NONE
};

/// Where the move is aimed instead of where it was, if a foe has attacked its user: the
/// move's `onModifyTarget`.
fn modify_target(battle: &Battle<'_>, user: PokemonId) -> Option<Position> {
    battle
        .last_damaged_by(user)
        .map(|attacker| attacker.position)
}
