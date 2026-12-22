//! The abilities the engine has ported, one file each.

mod drizzle;
mod drought;
mod electricsurge;
mod grassysurge;
mod intimidate;
mod prankster;
mod psychicsurge;
mod sandstream;
mod snowwarning;
mod speedboost;
mod stall;
mod swiftswim;
mod trace;

use super::Hooks;

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "prankster" => prankster::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "speedboost" => speedboost::HOOKS,
        "stall" => stall::HOOKS,
        "swiftswim" => swiftswim::HOOKS,
        "trace" => trace::HOOKS,
        _ => return None,
    })
}
