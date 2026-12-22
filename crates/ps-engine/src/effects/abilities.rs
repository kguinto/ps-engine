//! The abilities the engine has ported, one file each.

mod blaze;
mod clearbody;
mod cursedbody;
mod drizzle;
mod drought;
mod electricsurge;
mod grassysurge;
mod hypercutter;
mod innerfocus;
mod intimidate;
mod marvelscale;
mod mirrorarmor;
mod overgrow;
mod prankster;
mod pressure;
mod psychicsurge;
mod rockhead;
mod roughskin;
mod sandstream;
mod scrappy;
mod shadowtag;
mod snowwarning;
mod speedboost;
mod stall;
mod sturdy;
mod swiftswim;
mod trace;
mod unnerve;

use super::Hooks;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::modifier::Modifier;
use crate::stat_changes::Attempt;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, PokemonId, Tag, TypeName};

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "blaze" => blaze::HOOKS,
        "clearbody" => clearbody::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "innerfocus" => innerfocus::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "prankster" => prankster::HOOKS,
        "pressure" => pressure::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "rockhead" => rockhead::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "scrappy" => scrappy::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stall" => stall::HOOKS,
        "sturdy" => sturdy::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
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
