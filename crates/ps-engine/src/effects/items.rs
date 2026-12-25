//! The items the engine has ported, one file each, or one for a group that works the same
//! way, such as the berries that halve a hit of one type, the items that boost moves of
//! one type, or the Mega Stones.

mod adrenalineorb;
mod airballoon;
mod assaultvest;
mod brightpowder;
mod categoryboosters;
mod choiceband;
mod choicescarf;
mod choicespecs;
mod expertbelt;
mod focussash;
mod ironball;
mod kingsrock;
mod leek;
mod leftovers;
mod lifeorb;
mod lightball;
mod lightclay;
mod megastones;
mod metronome;
mod normalgem;
mod quickclaw;
mod resistberries;
mod rockyhelmet;
mod scopelens;
mod shellbell;
mod sitrusberry;
mod typeboosters;
mod weaknesspolicy;
mod whiteherb;
mod widelens;
mod zoomlens;

pub(crate) use kingsrock::flinch_chance;
pub(crate) use resistberries::halves_a_hit;

use super::Hooks;

/// What an item does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "adrenalineorb" => adrenalineorb::HOOKS,
        "airballoon" => airballoon::HOOKS,
        "assaultvest" => assaultvest::HOOKS,
        "brightpowder" => brightpowder::HOOKS,
        "choiceband" => choiceband::HOOKS,
        "choicescarf" => choicescarf::HOOKS,
        "choicespecs" => choicespecs::HOOKS,
        "expertbelt" => expertbelt::HOOKS,
        "focussash" => focussash::HOOKS,
        "ironball" => ironball::HOOKS,
        "kingsrock" => kingsrock::HOOKS,
        "leek" => leek::HOOKS,
        "leftovers" => leftovers::HOOKS,
        "lifeorb" => lifeorb::HOOKS,
        "lightball" => lightball::HOOKS,
        "lightclay" => lightclay::HOOKS,
        "metronome" => metronome::HOOKS,
        "muscleband" => categoryboosters::MUSCLE_BAND,
        "normalgem" => normalgem::HOOKS,
        "quickclaw" => quickclaw::HOOKS,
        "rockyhelmet" => rockyhelmet::HOOKS,
        "scopelens" => scopelens::HOOKS,
        "shellbell" => shellbell::HOOKS,
        "sitrusberry" => sitrusberry::HOOKS,
        "weaknesspolicy" => weaknesspolicy::HOOKS,
        "whiteherb" => whiteherb::HOOKS,
        "widelens" => widelens::HOOKS,
        "wiseglasses" => categoryboosters::WISE_GLASSES,
        "zoomlens" => zoomlens::HOOKS,
        _ => {
            return resistberries::hooks(id)
                .or_else(|| megastones::hooks(id))
                .or_else(|| typeboosters::hooks(id));
        }
    })
}
