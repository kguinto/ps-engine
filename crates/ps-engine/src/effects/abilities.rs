//! The abilities the engine has ported, one file each.

mod blaze;
mod clearbody;
mod compoundeyes;
mod cursedbody;
mod drizzle;
mod drought;
mod electricsurge;
mod flowerveil;
mod grassysurge;
mod hypercutter;
mod intimidate;
mod keeneye;
mod marvelscale;
mod mirrorarmor;
mod overgrow;
mod prankster;
mod psychicsurge;
mod roughskin;
mod sandstream;
mod sandveil;
mod shadowtag;
mod snowcloak;
mod snowwarning;
mod speedboost;
mod stall;
mod swiftswim;
mod trace;

pub(crate) use flowerveil::stops_status;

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
        "compoundeyes" => compoundeyes::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "flowerveil" => flowerveil::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "keeneye" => keeneye::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "prankster" => prankster::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "sandveil" => sandveil::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "snowcloak" => snowcloak::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stall" => stall::HOOKS,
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
