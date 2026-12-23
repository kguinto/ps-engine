//! The abilities the engine has ported, one file each.

mod blaze;
mod chlorophyll;
mod clearbody;
mod compoundeyes;
mod cursedbody;
mod drizzle;
mod drought;
mod electricsurge;
mod fairyaura;
mod flashfire;
mod flowerveil;
mod friendguard;
mod furcoat;
mod grassysurge;
mod guarddog;
mod guts;
mod hugepower;
mod hypercutter;
mod innerfocus;
mod intimidate;
mod keeneye;
mod marvelscale;
mod mirrorarmor;
mod overgrow;
mod parentalbond;
mod prankster;
mod pressure;
mod psychicsurge;
mod ripen;
mod rockhead;
mod roughskin;
mod sandforce;
mod sandstream;
mod sandveil;
mod scrappy;
mod shadowtag;
mod sheerforce;
mod snowcloak;
mod snowwarning;
mod solarpower;
mod solidrock;
mod speedboost;
mod stall;
mod sturdy;
mod suctioncups;
mod swiftswim;
mod technician;
mod thickfat;
mod trace;
mod unnerve;

pub(crate) use flashfire::CONDITION as FLASH_FIRE_CONDITION;
pub(crate) use sheerforce::drops_side_effects;

pub(crate) use flowerveil::stops_status;

use super::Hooks;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::Hit;
use crate::modifier::Modifier;
use crate::stat_changes::Attempt;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, PokemonId, Tag, TypeName};

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "blaze" => blaze::HOOKS,
        "chlorophyll" => chlorophyll::HOOKS,
        "clearbody" => clearbody::HOOKS,
        "compoundeyes" => compoundeyes::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "fairyaura" => fairyaura::HOOKS,
        "flashfire" => flashfire::HOOKS,
        "flowerveil" => flowerveil::HOOKS,
        "friendguard" => friendguard::HOOKS,
        "furcoat" => furcoat::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "guarddog" => guarddog::HOOKS,
        "guts" => guts::HOOKS,
        "hugepower" => hugepower::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "innerfocus" => innerfocus::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "keeneye" => keeneye::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "parentalbond" => parentalbond::HOOKS,
        "prankster" => prankster::HOOKS,
        "pressure" => pressure::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "rockhead" => rockhead::HOOKS,
        "ripen" => ripen::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "sandforce" => sandforce::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "sandveil" => sandveil::HOOKS,
        "scrappy" => scrappy::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "sheerforce" => sheerforce::HOOKS,
        "snowcloak" => snowcloak::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "solarpower" => solarpower::HOOKS,
        "solidrock" => solidrock::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stall" => stall::HOOKS,
        "sturdy" => sturdy::HOOKS,
        "suctioncups" => suctioncups::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
        "technician" => technician::HOOKS,
        "thickfat" => thickfat::HOOKS,
        "trace" => trace::HOOKS,
        "unnerve" => unnerve::HOOKS,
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

/// Inner Focus and Scrappy keep Intimidate from lowering their holder's Attack, and say
/// so with `-fail`, whoever caused it: Showdown's `onTryBoost` for them, which only
/// looks at a change to Attack that isn't 0.
fn blocks_intimidate(battle: &mut Battle<'_>, holder: PokemonId, attempt: &mut Attempt, id: &str) {
    let intimidate = Effect::Ability(AbilityId::new("intimidate").expect("an ability"));
    let atk = |&(stat, change): &(BoostStat, i8)| stat == BoostStat::Atk && change != 0;
    if attempt.effect != intimidate || !attempt.changes.iter().any(atk) {
        return;
    }
    attempt.changes.retain(|&(stat, _)| stat != BoostStat::Atk);
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    let of = Arg::Pokemon(battle.pokemon_ref(holder));
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(holder)),
        Arg::Text("unboost".into()),
        Arg::Stat(BoostStat::Atk),
        Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(ability)))),
        Arg::Tag(Tag::Of, Some(Box::new(of))),
    ];
    battle.add(LineKind::Fail, args);
}

/// Whether it's sunny, for Chlorophyll and Solar Power. Showdown asks the holder's
/// `effectiveWeather`, which only Utility Umbrella changes, and that isn't in Champions.
fn sunny(battle: &Battle<'_>) -> bool {
    battle.state.field().weather_is(Weather::SunnyDay)
}
