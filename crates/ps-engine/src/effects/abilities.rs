//! The abilities the engine has ported, one file each.

mod blaze;
mod chlorophyll;
mod clearbody;
mod cursedbody;
mod drizzle;
mod drought;
mod electricsurge;
mod fairyaura;
mod furcoat;
mod grassysurge;
mod guarddog;
mod guts;
mod hugepower;
mod hypercutter;
mod intimidate;
mod marvelscale;
mod mirrorarmor;
mod overgrow;
mod prankster;
mod psychicsurge;
mod roughskin;
mod sandforce;
mod sandstream;
mod shadowtag;
mod sheerforce;
mod snowwarning;
mod solarpower;
mod speedboost;
mod stall;
mod suctioncups;
mod swiftswim;
mod technician;
mod thickfat;
mod trace;

pub(crate) use sheerforce::drops_side_effects;

use super::Hooks;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::Hit;
use crate::modifier::Modifier;
use crate::{PokemonId, TypeName};

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "blaze" => blaze::HOOKS,
        "chlorophyll" => chlorophyll::HOOKS,
        "clearbody" => clearbody::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "fairyaura" => fairyaura::HOOKS,
        "furcoat" => furcoat::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "guarddog" => guarddog::HOOKS,
        "guts" => guts::HOOKS,
        "hugepower" => hugepower::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "prankster" => prankster::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "sandforce" => sandforce::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "sheerforce" => sheerforce::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "solarpower" => solarpower::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stall" => stall::HOOKS,
        "suctioncups" => suctioncups::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
        "technician" => technician::HOOKS,
        "thickfat" => thickfat::HOOKS,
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

/// Whether it's sunny, for Chlorophyll and Solar Power. Showdown asks the holder's
/// `effectiveWeather`, which only Utility Umbrella changes, and that isn't in Champions.
fn sunny(battle: &Battle<'_>) -> bool {
    battle.state.field().weather_is(Weather::SunnyDay)
}
