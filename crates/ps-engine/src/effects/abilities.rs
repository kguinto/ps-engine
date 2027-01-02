//! The abilities the engine has ported, one file each, and the table from an ability's id
//! to its hooks ([`hooks`]).
//!
//! A few files hold what several abilities share rather than an ability, and say so
//! first ("Not an ability"). The pieces that many of them call are brought in here, so an
//! ability's file reaches them as `super::`.

mod absorb;
mod adaptability;
mod aerilate;
mod aftermath;
mod analytic;
mod angerpoint;
mod anticipation;
mod armortail;
mod aromaveil;
mod auraguard;
mod battlearmor;
mod battlebond;
mod berserk;
mod bigpecks;
mod blaze;
mod bulletproof;
mod cheekpouch;
mod chlorophyll;
mod clearbody;
mod cloudnine;
mod colorchange;
mod commander;
mod competitive;
mod compoundeyes;
mod contact_status;
mod contact_through_protect;
mod contrary;
mod corrosion;
mod costar;
mod cudchew;
mod curiousmedicine;
mod cursedbody;
mod cutecharm;
mod damp;
mod defiant;
mod disguise;
mod download;
mod dragonize;
mod dragonsmaw;
mod drizzle;
mod drought;
mod dryskin;
mod eartheater;
mod eelevate;
mod effectspore;
mod electricsurge;
mod electromorphosis;
mod emergencyexit;
mod fairyaura;
mod filter;
mod firemane;
mod flamebody;
mod flashfire;
mod flowerveil;
mod fluffy;
mod forecast;
mod forewarn;
mod friendguard;
mod frisk;
mod furcoat;
mod galewings;
mod goodasgold;
mod gooey;
mod grasspelt;
mod grassysurge;
mod guarddog;
mod guts;
mod harvest;
mod healer;
mod heatproof;
mod heavymetal;
mod hospitality;
mod hugepower;
mod hungerswitch;
mod hustle;
mod hydration;
mod hypercutter;
mod icebody;
mod illuminate;
mod illusion;
mod immunity;
mod imposter;
mod infiltrator;
mod innardsout;
mod innerfocus;
mod insomnia;
mod intimidate;
mod ironfist;
mod justified;
mod keeneye;
mod klutz;
mod leafguard;
mod lightmetal;
mod lightningrod;
mod limber;
mod liquidooze;
mod liquidvoice;
mod longreach;
mod magicbounce;
mod magicguard;
mod magician;
mod magmaarmor;
mod marvelscale;
mod megalauncher;
mod megasol;
mod merciless;
mod mimicry;
mod minus;
mod mirrorarmor;
mod modifier_checks;
mod moldbreaker;
mod moody;
mod motordrive;
mod move_guard;
mod moxie;
mod multiscale;
mod mummy;
mod naturalcure;
mod noguard;
mod normal_type_change;
mod oblivious;
mod one_status;
mod opportunist;
mod overcoat;
mod overgrow;
mod owntempo;
mod parentalbond;
mod pickpocket;
mod pickup;
mod pixilate;
mod plus;
mod poisonheal;
mod poisonpoint;
mod poisontouch;
mod prankster;
mod pressure;
mod priority_guard;
mod protean;
mod psychicsurge;
mod punkrock;
mod purepower;
mod purifyingsalt;
mod queenlymajesty;
mod quickdraw;
mod quickfeet;
mod raindish;
mod raise_when_hit;
mod rattled;
mod receiver;
mod reckless;
mod refrigerate;
mod regenerator;
mod ripen;
mod rivalry;
mod rockhead;
mod roughskin;
mod runaway;
mod sandforce;
mod sandrush;
mod sandspit;
mod sandstream;
mod sandveil;
mod sapsipper;
mod scrappy;
mod screencleaner;
mod seedsower;
mod shadowtag;
mod sharpness;
mod shedskin;
mod sheerforce;
mod shellarmor;
mod shielddust;
mod simple;
mod skilllink;
mod slowstart;
mod slushrush;
mod sniper;
mod snowcloak;
mod snowwarning;
mod solarpower;
mod solidrock;
mod soundproof;
mod specialorder;
mod speedboost;
mod spicyspray;
mod stakeout;
mod stall;
mod stalwart;
mod stamina;
mod stancechange;
mod stat_drops;
mod r#static;
mod steadfast;
mod steelyspirit;
mod stench;
mod stickyhold;
mod stormdrain;
mod strongjaw;
mod sturdy;
mod suctioncups;
mod superluck;
mod supersweetsyrup;
mod supremeoverlord;
mod surgesurfer;
mod swarm;
mod sweetveil;
mod swiftswim;
mod symbiosis;
mod synchronize;
mod tangledfeet;
mod technician;
mod telepathy;
mod teravolt;
mod thermalexchange;
mod thickfat;
mod torrent;
mod toughclaws;
mod toxicboost;
mod toxicdebris;
mod trace;
mod transistor;
mod turboblaze;
mod unaware;
mod unburden;
mod unnerve;
mod vitalspirit;
mod voltabsorb;
mod wanderingspirit;
mod waterabsorb;
mod waterbubble;
mod watercompaction;
mod waterveil;
mod weakarmor;
mod whitesmoke;
mod zerotohero;

pub use flashfire::FlashFire;
pub(crate) use flashfire::{
    CONDITION as FLASH_FIRE_CONDITION, EVENTS as FLASH_FIRE_EVENTS, took as flash_fire_took,
};
pub(crate) use sheerforce::{suppresses_secondaries, took_side_effects};
pub use unburden::Unburden;
pub(crate) use unburden::{CONDITION as UNBURDEN_CONDITION, EVENTS as UNBURDEN_EVENTS};

use absorb::{absorb, heal_quarter, raise_attack, raise_special_attack, raise_speed};
use modifier_checks::{PINCH_PRIORITY, flagged, pinch, plus_or_minus, sunny};
use move_guard::keep_off;
use priority_guard::guard;
use raise_when_hit::raise_when_hit;

use super::Hooks;

/// What an ability does, or `None` if it isn't ported.
#[expect(
    clippy::too_many_lines,
    reason = "a lookup table with one line per ported ability, not logic"
)]
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "adaptability" => adaptability::HOOKS,
        "aerilate" => aerilate::HOOKS,
        "aftermath" => aftermath::HOOKS,
        "analytic" => analytic::HOOKS,
        "angerpoint" => angerpoint::HOOKS,
        "anticipation" => anticipation::HOOKS,
        "armortail" => armortail::HOOKS,
        "aromaveil" => aromaveil::HOOKS,
        "auraguard" => auraguard::HOOKS,
        "battlearmor" => battlearmor::HOOKS,
        "battlebond" => battlebond::HOOKS,
        "berserk" => berserk::HOOKS,
        "bigpecks" => bigpecks::HOOKS,
        "blaze" => blaze::HOOKS,
        "bulletproof" => bulletproof::HOOKS,
        "cheekpouch" => cheekpouch::HOOKS,
        "chlorophyll" => chlorophyll::HOOKS,
        "clearbody" => clearbody::HOOKS,
        "cloudnine" => cloudnine::HOOKS,
        "colorchange" => colorchange::HOOKS,
        "commander" => commander::HOOKS,
        "competitive" => competitive::HOOKS,
        "compoundeyes" => compoundeyes::HOOKS,
        "contrary" => contrary::HOOKS,
        "corrosion" => corrosion::HOOKS,
        "costar" => costar::HOOKS,
        "curiousmedicine" => curiousmedicine::HOOKS,
        "cudchew" => cudchew::HOOKS,
        "cursedbody" => cursedbody::HOOKS,
        "cutecharm" => cutecharm::HOOKS,
        "damp" => damp::HOOKS,
        "defiant" => defiant::HOOKS,
        "disguise" => disguise::HOOKS,
        "download" => download::HOOKS,
        "dragonize" => dragonize::HOOKS,
        "dragonsmaw" => dragonsmaw::HOOKS,
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "dryskin" => dryskin::HOOKS,
        "eartheater" => eartheater::HOOKS,
        "eelevate" => eelevate::HOOKS,
        "effectspore" => effectspore::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "piercingdrill" | "unseenfist" => contact_through_protect::HOOKS,
        "electromorphosis" => electromorphosis::HOOKS,
        "emergencyexit" => emergencyexit::HOOKS,
        "fairyaura" => fairyaura::HOOKS,
        "filter" => filter::HOOKS,
        "firemane" => firemane::HOOKS,
        "flamebody" => flamebody::HOOKS,
        "flashfire" => flashfire::HOOKS,
        "flowerveil" => flowerveil::HOOKS,
        "fluffy" => fluffy::HOOKS,
        "forecast" => forecast::HOOKS,
        "forewarn" => forewarn::HOOKS,
        "friendguard" => friendguard::HOOKS,
        "frisk" => frisk::HOOKS,
        "furcoat" => furcoat::HOOKS,
        "galewings" => galewings::HOOKS,
        "goodasgold" => goodasgold::HOOKS,
        "gooey" => gooey::HOOKS,
        "grasspelt" => grasspelt::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "guarddog" => guarddog::HOOKS,
        "guts" => guts::HOOKS,
        "harvest" => harvest::HOOKS,
        "healer" => healer::HOOKS,
        "heatproof" => heatproof::HOOKS,
        "heavymetal" => heavymetal::HOOKS,
        "hospitality" => hospitality::HOOKS,
        "hugepower" => hugepower::HOOKS,
        "hungerswitch" => hungerswitch::HOOKS,
        "hustle" => hustle::HOOKS,
        "hydration" => hydration::HOOKS,
        "hypercutter" => hypercutter::HOOKS,
        "icebody" => icebody::HOOKS,
        "illuminate" => illuminate::HOOKS,
        "illusion" => illusion::HOOKS,
        "immunity" => immunity::HOOKS,
        "imposter" => imposter::HOOKS,
        "infiltrator" => infiltrator::HOOKS,
        "innardsout" => innardsout::HOOKS,
        "innerfocus" => innerfocus::HOOKS,
        "insomnia" => insomnia::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "ironfist" => ironfist::HOOKS,
        "justified" => justified::HOOKS,
        "keeneye" => keeneye::HOOKS,
        "klutz" => klutz::HOOKS,
        "leafguard" => leafguard::HOOKS,
        "libero" => protean::LIBERO,
        "lightmetal" => lightmetal::HOOKS,
        "lightningrod" => lightningrod::HOOKS,
        "limber" => limber::HOOKS,
        "liquidooze" => liquidooze::HOOKS,
        "liquidvoice" => liquidvoice::HOOKS,
        "longreach" => longreach::HOOKS,
        "magicbounce" => magicbounce::HOOKS,
        "magicguard" => magicguard::HOOKS,
        "magician" => magician::HOOKS,
        "magmaarmor" => magmaarmor::HOOKS,
        "marvelscale" => marvelscale::HOOKS,
        "megalauncher" => megalauncher::HOOKS,
        "megasol" => megasol::HOOKS,
        "merciless" => merciless::HOOKS,
        "mimicry" => mimicry::HOOKS,
        "minus" => minus::HOOKS,
        "mirrorarmor" => mirrorarmor::HOOKS,
        "moldbreaker" => moldbreaker::HOOKS,
        "moody" => moody::HOOKS,
        "motordrive" => motordrive::HOOKS,
        "moxie" => moxie::HOOKS,
        "multiscale" => multiscale::HOOKS,
        "naturalcure" => naturalcure::HOOKS,
        "mummy" => mummy::HOOKS,
        "noguard" => noguard::HOOKS,
        "oblivious" => oblivious::HOOKS,
        "opportunist" => opportunist::HOOKS,
        "overcoat" => overcoat::HOOKS,
        "overgrow" => overgrow::HOOKS,
        "owntempo" => owntempo::HOOKS,
        "parentalbond" => parentalbond::HOOKS,
        "pickpocket" => pickpocket::HOOKS,
        "pickup" => pickup::HOOKS,
        "pixilate" => pixilate::HOOKS,
        "plus" => plus::HOOKS,
        "poisonheal" => poisonheal::HOOKS,
        "poisonpoint" => poisonpoint::HOOKS,
        "poisontouch" => poisontouch::HOOKS,
        "prankster" => prankster::HOOKS,
        "pressure" => pressure::HOOKS,
        "protean" => protean::PROTEAN,
        "psychicsurge" => psychicsurge::HOOKS,
        "punkrock" => punkrock::HOOKS,
        "purepower" => purepower::HOOKS,
        "purifyingsalt" => purifyingsalt::HOOKS,
        "queenlymajesty" => queenlymajesty::HOOKS,
        "quickdraw" => quickdraw::HOOKS,
        "quickfeet" => quickfeet::HOOKS,
        "raindish" => raindish::HOOKS,
        "rattled" => rattled::HOOKS,
        "receiver" => receiver::HOOKS,
        "reckless" => reckless::HOOKS,
        "refrigerate" => refrigerate::HOOKS,
        "regenerator" => regenerator::HOOKS,
        "ripen" => ripen::HOOKS,
        "rivalry" => rivalry::HOOKS,
        "rockhead" => rockhead::HOOKS,
        "roughskin" => roughskin::HOOKS,
        "runaway" => runaway::HOOKS,
        "sandforce" => sandforce::HOOKS,
        "sandrush" => sandrush::HOOKS,
        "sandspit" => sandspit::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "sandveil" => sandveil::HOOKS,
        "sapsipper" => sapsipper::HOOKS,
        "scrappy" => scrappy::HOOKS,
        "screencleaner" => screencleaner::HOOKS,
        "seedsower" => seedsower::HOOKS,
        "shadowtag" => shadowtag::HOOKS,
        "sharpness" => sharpness::HOOKS,
        "shedskin" => shedskin::HOOKS,
        "sheerforce" => sheerforce::HOOKS,
        "shellarmor" => shellarmor::HOOKS,
        "shielddust" => shielddust::HOOKS,
        "simple" => simple::HOOKS,
        "skilllink" => skilllink::HOOKS,
        "slowstart" => slowstart::HOOKS,
        "slushrush" => slushrush::HOOKS,
        "sniper" => sniper::HOOKS,
        "snowcloak" => snowcloak::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "solarpower" => solarpower::HOOKS,
        "solidrock" => solidrock::HOOKS,
        "soundproof" => soundproof::HOOKS,
        "specialorder" => specialorder::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "spicyspray" => spicyspray::HOOKS,
        "stakeout" => stakeout::HOOKS,
        "stall" => stall::HOOKS,
        "stalwart" => stalwart::HOOKS,
        "stamina" => stamina::HOOKS,
        "stancechange" => stancechange::HOOKS,
        "telepathy" => telepathy::HOOKS,
        "waterabsorb" => waterabsorb::HOOKS,
        "static" => r#static::HOOKS,
        "steadfast" => steadfast::HOOKS,
        "steelyspirit" => steelyspirit::HOOKS,
        "stench" => stench::HOOKS,
        "stickyhold" => stickyhold::HOOKS,
        "stormdrain" => stormdrain::HOOKS,
        "strongjaw" => strongjaw::HOOKS,
        "sturdy" => sturdy::HOOKS,
        "suctioncups" => suctioncups::HOOKS,
        "superluck" => superluck::HOOKS,
        "supersweetsyrup" => supersweetsyrup::HOOKS,
        "supremeoverlord" => supremeoverlord::HOOKS,
        "surgesurfer" => surgesurfer::HOOKS,
        "swarm" => swarm::HOOKS,
        "sweetveil" => sweetveil::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
        "symbiosis" => symbiosis::HOOKS,
        "synchronize" => synchronize::HOOKS,
        "tangledfeet" => tangledfeet::HOOKS,
        "technician" => technician::HOOKS,
        "teravolt" => teravolt::HOOKS,
        "thermalexchange" => thermalexchange::HOOKS,
        "thickfat" => thickfat::HOOKS,
        "torrent" => torrent::HOOKS,
        "toughclaws" => toughclaws::HOOKS,
        "toxicboost" => toxicboost::HOOKS,
        "toxicdebris" => toxicdebris::HOOKS,
        "trace" => trace::HOOKS,
        "transistor" => transistor::HOOKS,
        "turboblaze" => turboblaze::HOOKS,
        "unaware" => unaware::HOOKS,
        "unburden" => unburden::HOOKS,
        "unnerve" => unnerve::HOOKS,
        "vitalspirit" => vitalspirit::HOOKS,
        "voltabsorb" => voltabsorb::HOOKS,
        "wanderingspirit" => wanderingspirit::HOOKS,
        "waterbubble" => waterbubble::HOOKS,
        "watercompaction" => watercompaction::HOOKS,
        "waterveil" => waterveil::HOOKS,
        "weakarmor" => weakarmor::HOOKS,
        "whitesmoke" => whitesmoke::HOOKS,
        "zerotohero" => zerotohero::HOOKS,
        _ => return None,
    })
}
