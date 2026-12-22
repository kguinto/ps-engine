//! The abilities the engine has ported, one file each.

mod drizzle;
mod drought;
mod electricsurge;
mod grassysurge;
mod intimidate;
mod psychicsurge;
mod sandstream;
mod snowwarning;
mod speedboost;

use super::Hooks;

/// What an ability does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "drizzle" => drizzle::HOOKS,
        "drought" => drought::HOOKS,
        "electricsurge" => electricsurge::HOOKS,
        "grassysurge" => grassysurge::HOOKS,
        "intimidate" => intimidate::HOOKS,
        "psychicsurge" => psychicsurge::HOOKS,
        "sandstream" => sandstream::HOOKS,
        "snowwarning" => snowwarning::HOOKS,
        "speedboost" => speedboost::HOOKS,
        _ => return None,
    })
}
