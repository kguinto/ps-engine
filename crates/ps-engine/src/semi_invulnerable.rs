//! The conditions that keep a Pokémon out of reach between the two turns of a move such
//! as Fly or Dig (`two_turn.rs`): Showdown's `isSemiInvulnerable`, and what each of the
//! moves' own conditions does.
//!
//! While one is there, moves aimed at its holder miss it, as the first of the steps that
//! decide which targets a move reaches (`hit_steps.rs`), through the `Invulnerability`
//! event (`invulnerability.rs`), unless No Guard or Lock-On lets the move through. In
//! the air from Fly or Bounce, a Pokémon is reached only by the moves that reach the sky,
//! such as Thunder and Hurricane; underground from Dig, only by Earthquake; underwater
//! from Dive, only by Surf and Whirlpool; and out of sight from Phantom Force, by none.
//! Those that reach Dig's and Dive's holders do twice the damage, as a final modifier
//! (`onSourceModifyDamage`, `damage/final_modifiers.rs`), and the sandstorm doesn't hurt
//! those holders (`onImmunity`, `status_immunity.rs`). Showdown's immunity to hail too
//! isn't needed, as Champions has no hail, and Fly's and Bounce's doubled damage from
//! Gust and Twister can't happen, as neither move is in Champions.
//!
//! Terrains don't heal a Pokémon out of reach or keep a status off it
//! (`conditions/terrain.rs`, `status_guards.rs`). Gravity brings down a Pokémon in the
//! middle of Fly or Bounce (`moves/gravity.rs`, `two_turn.rs`).
//!
//! It also holds the conditions' state structs, [`Bounce`], [`Dig`], [`Dive`], [`Fly`] and
//! [`PhantomForce`], which the matching variants of
//! [`Volatile`](crate::conditions::Volatile) wrap.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};
use crate::invulnerability::{Invulnerability, Reach};
use crate::status_immunity::{Immunity, ImmunityTo};
use crate::{MoveId, Pokemon};
use serde::{Deserialize, Serialize};

/// Whether a Pokémon is out of reach in the middle of a two-turn move, as Showdown's
/// `isSemiInvulnerable`.
pub(crate) fn semi_invulnerable(pokemon: &Pokemon) -> bool {
    let volatiles = pokemon.volatiles();
    volatiles.get::<Bounce>().is_some()
        || volatiles.get::<Fly>().is_some()
        || volatiles.get::<Dig>().is_some()
        || volatiles.get::<Dive>().is_some()
        || volatiles.get::<PhantomForce>().is_some()
}

/// The moves that reach a Pokémon in the air from Fly or Bounce.
const REACH_THE_SKY: [&str; 7] = [
    "gust",
    "twister",
    "skyuppercut",
    "thunder",
    "hurricane",
    "smackdown",
    "thousandarrows",
];

/// The moves that reach a Pokémon underground from Dig, and do twice the damage to it.
const REACH_UNDERGROUND: [&str; 2] = ["earthquake", "magnitude"];

/// The moves that reach a Pokémon underwater from Dive, and do twice the damage to it.
const REACH_UNDERWATER: [&str; 2] = ["surf", "whirlpool"];

/// What Fly's and Bounce's conditions do at the moments the event runner runs: their
/// holder dodges every move but those that reach the sky (`onInvulnerability`).
pub(crate) const IN_THE_AIR_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, id| Ok(dodges(&REACH_THE_SKY, id)),
    }),
    ..Hooks::NONE
};

/// What Dig's condition does at the moments the event runner runs: its holder dodges
/// every move but those that reach underground, which do twice the damage to it, and
/// the sandstorm doesn't hurt it.
pub(crate) const DIG_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, id| Ok(dodges(&REACH_UNDERGROUND, id)),
    }),
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, hit, _| Ok(doubled(&REACH_UNDERGROUND, hit.usable.id)),
    }),
    immunity: Some(SANDSTORM_IMMUNITY),
    ..Hooks::NONE
};

/// What Dive's condition does at the moments the event runner runs: its holder dodges
/// every move but those that reach underwater, which do twice the damage to it, and the
/// sandstorm doesn't hurt it.
pub(crate) const DIVE_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, id| Ok(dodges(&REACH_UNDERWATER, id)),
    }),
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, hit, _| Ok(doubled(&REACH_UNDERWATER, hit.usable.id)),
    }),
    immunity: Some(SANDSTORM_IMMUNITY),
    ..Hooks::NONE
};

/// Whether the holder dodges move `id`, which reaches it only if it's one of `reaching`.
fn dodges(reaching: &[&str], id: MoveId) -> Option<Reach> {
    (!reaching.contains(&id.as_str())).then_some(Reach::Dodged)
}

/// Twice the damage from move `id` if it's one of `reaching`.
fn doubled(reaching: &[&str], id: MoveId) -> Option<Modifier> {
    reaching.contains(&id.as_str()).then_some(Modifier::DOUBLE)
}

/// Dig's and Dive's immunity to the sandstorm.
const SANDSTORM_IMMUNITY: Immunity = Immunity {
    priority: 0,
    run: |_, _, _, to| to == ImmunityTo::Sandstorm,
};

/// What Phantom Force's condition does at the moments the event runner runs: its holder
/// dodges every move (`onInvulnerability`).
pub(crate) const PHANTOM_FORCE_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, _| Ok(Some(Reach::Dodged)),
    }),
    ..Hooks::NONE
};

/// Bounce's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Bounce {}

/// Dig's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Dig {}

/// Dive's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Dive {}

/// Fly's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Fly {}

/// Phantom Force's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PhantomForce {}
