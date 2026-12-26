//! Terrain Pulse: a Normal move of 50 power, which on a terrain, if its user is on the
//! ground, takes the terrain's type and doubles its power: Electric on Electric Terrain,
//! Grass on Grassy Terrain, Fairy on Misty Terrain and Psychic on Psychic Terrain.
//!
//! Its own `onModifyType` picks the type as it's used (`modify_type.rs`), before the
//! abilities that change a Normal move's type, as Pixilate does, which then leave it
//! alone. Its `onModifyMove` doubles its power then too; here the power is worked out
//! with the damage instead, by the same terrain and the same check of the ground, which
//! nothing between the two can change. Showdown reads the terrain directly here, and
//! doesn't ask whether the user is in the middle of a two-turn move.

use super::AttackHooks;
use crate::PokemonId;
use crate::TypeName;
use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::effects::Hooks;
use crate::grounded::Grounded;
use crate::modify_type::ModifyType;

/// Its power: doubled on a terrain, if its user is on the ground.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        Ok(if terrain(battle, hit.user).is_some() {
            base * 2
        } else {
            base
        })
    }),
    ..AttackHooks::NONE
};

/// Its own handler in the `ModifyType` event: the terrain's type, if there's a terrain
/// and its user is on the ground.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: 0,
        run: |battle, user, usable| {
            if let Some(terrain) = terrain(battle, user) {
                usable.kind = Some(match terrain {
                    Terrain::ElectricTerrain => TypeName::Electric,
                    Terrain::GrassyTerrain => TypeName::Grass,
                    Terrain::MistyTerrain => TypeName::Fairy,
                    Terrain::PsychicTerrain => TypeName::Psychic,
                });
            }
        },
    }),
    ..Hooks::NONE
};

/// The terrain, if there is one and the user is on the ground.
fn terrain(battle: &Battle<'_>, user: PokemonId) -> Option<Terrain> {
    let terrain = *battle.state.field().terrain()?.condition();
    (battle.grounded(user) == Grounded::Yes).then_some(terrain)
}
