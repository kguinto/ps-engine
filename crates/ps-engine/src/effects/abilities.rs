//! The abilities the engine has ported, one file each.

mod blaze;
mod clearbody;
mod cursedbody;
mod drizzle;
mod drought;
mod electricsurge;
mod flamebody;
mod grassysurge;
mod guarddog;
mod hypercutter;
mod insomnia;
mod intimidate;
mod marvelscale;
mod mirrorarmor;
mod overgrow;
mod prankster;
mod psychicsurge;
mod roughskin;
mod sandstream;
mod shadowtag;
mod snowwarning;
mod speedboost;
mod stall;
mod suctioncups;
mod sweetveil;
mod swiftswim;
mod trace;

use super::Hooks;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::modifier::Modifier;
use crate::{PokemonId, TypeName};

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "blaze" => blaze::HOOKS,
        "clearbody" => clearbody::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "flamebody" => flamebody::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "guarddog" => guarddog::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "insomnia" => insomnia::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "prankster" => prankster::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stall" => stall::HOOKS,
        "suctioncups" => suctioncups::HOOKS,
        "sweetveil" => sweetveil::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
        "trace" => trace::HOOKS,
        _ => return None,
    })
}

/// The boost of Blaze and Overgrow: half again to moves of one type once the holder is
/// down to a third of its HP or less. Showdown's priority for it is 5, for both Attack
/// and Special Attack.
fn pinch(
    battle: &Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    kind: TypeName,
) -> Option<Modifier> {
    let pokemon = battle.state.pokemon(holder);
    // Showdown: hp <= maxhp / 3, in floating point.
    let low = u32::from(pokemon.hp()) * 3 <= u32::from(pokemon.stats().hp);
    (hit.kind() == kind && low).then_some(Modifier::ONE_AND_A_HALF)
}

/// Showdown's priority for Blaze and Overgrow.
const PINCH_PRIORITY: i8 = 5;
