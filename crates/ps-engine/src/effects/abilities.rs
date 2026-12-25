//! The abilities the engine has ported, one file each.

mod adaptability;
mod analytic;
mod auraguard;
mod blaze;
mod chlorophyll;
mod clearbody;
mod compoundeyes;
mod cursedbody;
mod damp;
mod dragonsmaw;
mod drizzle;
mod drought;
mod electricsurge;
mod emergencyexit;
mod fairyaura;
mod filter;
mod firemane;
mod flamebody;
mod flashfire;
mod flowerveil;
mod fluffy;
mod friendguard;
mod furcoat;
mod grassysurge;
mod guarddog;
mod guts;
mod heatproof;
mod hugepower;
mod hustle;
mod hypercutter;
mod icebody;
mod immunity;
mod innerfocus;
mod insomnia;
mod intimidate;
mod ironfist;
mod keeneye;
mod lightningrod;
mod marvelscale;
mod megalauncher;
mod minus;
mod mirrorarmor;
mod moldbreaker;
mod multiscale;
mod noguard;
mod overgrow;
mod parentalbond;
mod plus;
mod prankster;
mod pressure;
mod psychicsurge;
mod punkrock;
mod purepower;
mod purifyingsalt;
mod quickfeet;
mod reckless;
mod ripen;
mod rivalry;
mod rockhead;
mod roughskin;
mod sandforce;
mod sandstream;
mod sandveil;
mod scrappy;
mod shadowtag;
mod sharpness;
mod sheerforce;
mod shielddust;
mod sniper;
mod snowcloak;
mod snowwarning;
mod solarpower;
mod solidrock;
mod speedboost;
mod stakeout;
mod stall;
mod steelyspirit;
mod stormdrain;
mod strongjaw;
mod sturdy;
mod suctioncups;
mod swarm;
mod sweetveil;
mod swiftswim;
mod symbiosis;
mod technician;
mod teravolt;
mod thickfat;
mod torrent;
mod toughclaws;
mod trace;
mod transistor;
mod turboblaze;
mod unnerve;
mod voltabsorb;
mod waterbubble;

pub use flashfire::FlashFire;
pub(crate) use flashfire::{
    CONDITION as FLASH_FIRE_CONDITION, EVENTS as FLASH_FIRE_EVENTS, took as flash_fire_took,
};
pub(crate) use sheerforce::drops_side_effects;

use ps_data::MoveFlag;

use super::Hooks;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::Hit;
use crate::stat_changes::Attempt;
use crate::status_immunity::{Immunity, ImmunityTo};
use crate::try_hit::MoveAtTarget;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, PokemonId, StepError, TypeName};

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "adaptability" => adaptability::HOOKS,
        "analytic" => analytic::HOOKS,
        "auraguard" => auraguard::HOOKS,
        "blaze" => blaze::HOOKS,
        "chlorophyll" => chlorophyll::HOOKS,
        "clearbody" => clearbody::HOOKS,
        "compoundeyes" => compoundeyes::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "damp" => damp::HOOKS,
        "dragonsmaw" => dragonsmaw::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "emergencyexit" => emergencyexit::HOOKS,
        "fairyaura" => fairyaura::HOOKS,
        "filter" => filter::HOOKS,
        "firemane" => firemane::HOOKS,
        "flamebody" => flamebody::HOOKS,
        "flashfire" => flashfire::HOOKS,
        "flowerveil" => flowerveil::HOOKS,
        "fluffy" => fluffy::HOOKS,
        "friendguard" => friendguard::HOOKS,
        "furcoat" => furcoat::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "guarddog" => guarddog::HOOKS,
        "guts" => guts::HOOKS,
        "heatproof" => heatproof::HOOKS,
        "hugepower" => hugepower::HOOKS,
        "hustle" => hustle::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "icebody" => icebody::HOOKS,
        "immunity" => immunity::HOOKS,
        "innerfocus" => innerfocus::HOOKS,
        "insomnia" => insomnia::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "ironfist" => ironfist::HOOKS,
        "keeneye" => keeneye::HOOKS,
        "lightningrod" => lightningrod::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "megalauncher" => megalauncher::HOOKS,
        "minus" => minus::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "moldbreaker" => moldbreaker::HOOKS,
        "multiscale" => multiscale::HOOKS,
        "noguard" => noguard::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "parentalbond" => parentalbond::HOOKS,
        "plus" => plus::HOOKS,
        "prankster" => prankster::HOOKS,
        "pressure" => pressure::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "punkrock" => punkrock::HOOKS,
        "purepower" => purepower::HOOKS,
        "purifyingsalt" => purifyingsalt::HOOKS,
        "quickfeet" => quickfeet::HOOKS,
        "reckless" => reckless::HOOKS,
        "ripen" => ripen::HOOKS,
        "rivalry" => rivalry::HOOKS,
        "rockhead" => rockhead::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "sandforce" => sandforce::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "sandveil" => sandveil::HOOKS,
        "scrappy" => scrappy::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "sharpness" => sharpness::HOOKS,
        "sheerforce" => sheerforce::HOOKS,
        "shielddust" => shielddust::HOOKS,
        "sniper" => sniper::HOOKS,
        "snowcloak" => snowcloak::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "solarpower" => solarpower::HOOKS,
        "solidrock" => solidrock::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stakeout" => stakeout::HOOKS,
        "stall" => stall::HOOKS,
        "steelyspirit" => steelyspirit::HOOKS,
        "stormdrain" => stormdrain::HOOKS,
        "strongjaw" => strongjaw::HOOKS,
        "sturdy" => sturdy::HOOKS,
        "suctioncups" => suctioncups::HOOKS,
        "swarm" => swarm::HOOKS,
        "sweetveil" => sweetveil::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
        "symbiosis" => symbiosis::HOOKS,
        "technician" => technician::HOOKS,
        "teravolt" => teravolt::HOOKS,
        "thickfat" => thickfat::HOOKS,
        "torrent" => torrent::HOOKS,
        "toughclaws" => toughclaws::HOOKS,
        "trace" => trace::HOOKS,
        "transistor" => transistor::HOOKS,
        "turboblaze" => turboblaze::HOOKS,
        "unnerve" => unnerve::HOOKS,
        "voltabsorb" => voltabsorb::HOOKS,
        "waterbubble" => waterbubble::HOOKS,
        _ => return None,
    })
}

/// The boost of the pinch abilities, such as Blaze: half again to moves of one type once
/// the holder is down to a third of its HP or less. Showdown's priority for it is 5, for
/// both Attack and Special Attack.
fn pinch(
    battle: &Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    kind: TypeName,
) -> Option<Modifier> {
    let pokemon = battle.state.pokemon(holder);
    // Showdown: hp <= maxhp / 3, in floating point.
    let low = u32::from(pokemon.hp()) * 3 <= u32::from(pokemon.stats().hp);
    (hit.kind() == Some(kind) && low).then_some(Modifier::ONE_AND_A_HALF)
}

/// Showdown's priority for the pinch abilities.
const PINCH_PRIORITY: i8 = 5;

/// Whether a hit's move has a flag in its data, as Showdown's `move.flags`.
fn flagged(hit: &Hit<'_>, flag: MoveFlag) -> bool {
    hit.usable.data.flags.contains(&flag)
}

/// The boost of Plus and Minus: half again to their holder's Special Attack while an
/// ally on the field has either, at priority 5. Showdown's `allies` leaves out the
/// holder and those with no HP left.
fn plus_or_minus(battle: &Battle<'_>, holder: PokemonId) -> Option<Modifier> {
    let partner = battle.allies_and_self(holder).into_iter().any(|ally| {
        ally != holder && (battle.has_ability(ally, "plus") || battle.has_ability(ally, "minus"))
    });
    partner.then_some(Modifier::ONE_AND_A_HALF)
}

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
    let of = battle.pokemon_arg(holder);
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Text("unboost".into()),
        Arg::Stat(BoostStat::Atk),
        Arg::from_effect(ability),
        Arg::of(of),
    ];
    battle.add(LineKind::Fail, args);
}

/// Whether it's sunny, for Chlorophyll and Solar Power. Showdown asks the holder's
/// `effectiveWeather`, which only Utility Umbrella changes, and that isn't in Champions.
fn sunny(battle: &Battle<'_>) -> bool {
    battle.state.field().weather_is(Weather::SunnyDay)
}

/// Sand Veil's and Sand Force's `onImmunity`: a sandstorm doesn't hurt their holder
/// (`status_immunity.rs`).
const SANDSTORM_IMMUNITY: Immunity = Immunity {
    priority: 0,
    run: |_, _, _, to| to == ImmunityTo::Sandstorm,
};

/// Volt Absorb's, Lightning Rod's and Storm Drain's `onTryHit`: a move of their type
/// aimed at their holder by someone else does nothing to it. `act` says whether the
/// ability did anything instead, as healing or raising a stat; if not, the holder is
/// immune, `-immune|…|[from] ability: …`. Either way the move goes no further at it.
fn absorb(
    battle: &mut Battle<'_>,
    at: &MoveAtTarget<'_>,
    kind: TypeName,
    id: &str,
    act: fn(&mut Battle<'_>, PokemonId, PokemonId, Effect) -> Result<bool, StepError>,
) -> Result<bool, StepError> {
    let (holder, user) = (at.target, at.user);
    if holder == user || at.usable.kind != Some(kind) {
        return Ok(true);
    }
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    if !act(battle, holder, user, ability)? {
        let args = vec![battle.pokemon_arg(holder), Arg::from_effect(ability)];
        battle.add(LineKind::Immune, args);
    }
    Ok(false)
}

/// Lightning Rod's and Storm Drain's way of absorbing a move: raising Special Attack by
/// one, caused by the move's user.
fn raise_special_attack(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    ability: Effect,
) -> Result<bool, StepError> {
    battle.boost(holder, &[(BoostStat::Spa, 1)], Some(user), ability, false)
}
