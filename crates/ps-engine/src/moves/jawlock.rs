//! Jaw Lock: an attack after which neither its user nor its target can switch out, until
//! one of them leaves the field.
//!
//! Once its damage is dealt (Showdown's `onHit`), it traps its user, linked to the
//! target, then the target, linked to its user (`conditions/trapped.rs`), each saying
//! `-activate|p1a: Snorlax|trapped`. So each has both `trapped` and `trapper`, and either
//! leaving, by switching or fainting, frees the other. It traps neither if either is a
//! Ghost type, which can't be trapped, or either is trapped that way already, as by Mean
//! Look or No Retreat; nor if the hit knocked the target out, as a condition doesn't
//! start on a Pokémon with no HP. None of that makes the attack fail. A target behind a
//! substitute isn't trapped, as the hit doesn't reach it.
//!
//! Before 2026.9.9 it checks neither first: it traps each that it can, so a Pokémon is
//! trapped even when its foe is a Ghost type, which the type chart keeps free, or is
//! trapped already. Jaw Lock isn't in M-A or M-B, so no legal battle in those patches
//! uses it.

use super::AttackHooks;
use crate::battle::Battle;
use crate::conditions::trapped;
use crate::trap_pokemon::can_be_trapped;
use crate::{PokemonId, StepError};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    hit: Some(hit),
    ..AttackHooks::NONE
};

#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn hit(battle: &mut Battle<'_>, user: PokemonId, target: PokemonId) -> Result<(), StepError> {
    if trapped::moves_check_ghosts(battle)
        && (!can_be_trapped(battle, user)
            || !can_be_trapped(battle, target)
            || trapped::has(battle, user)
            || trapped::has(battle, target))
    {
        return Ok(());
    }
    trapped::start(battle, user, target);
    trapped::start(battle, target, user);
    Ok(())
}
