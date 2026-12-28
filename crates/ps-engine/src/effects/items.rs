//! The items the engine has ported, one file each, or one for a group that works the same
//! way, such as the berries that halve a hit of one type or cure a status, the items that
//! boost moves of one type, the terrain seeds, or the Mega Stones.

mod adrenalineorb;
mod airballoon;
mod assaultvest;
mod bigroot;
mod brightpowder;
mod categoryboosters;
mod choiceband;
mod choicescarf;
mod choicespecs;
mod cureberries;
mod ejectbutton;
mod expertbelt;
mod focusband;
mod focussash;
mod ironball;
mod kingsrock;
mod leek;
mod leftovers;
mod leppaberry;
mod lifeorb;
mod lightball;
mod lightclay;
mod megastones;
mod mentalherb;
mod metronome;
mod mirrorherb;
mod normalgem;
mod oranberry;
mod orbs;
mod quickclaw;
mod redcard;
mod resistberries;
mod rockyhelmet;
mod scopelens;
mod shedshell;
mod shellbell;
mod sitrusberry;
mod terrainseeds;
mod typeboosters;
mod weaknesspolicy;
mod whiteherb;
mod widelens;
mod zoomlens;

pub(crate) use kingsrock::flinch_chance;
pub(crate) use resistberries::halves_a_hit;
pub(crate) use {
    mentalherb::flung_at as mental_herb_flung_at, whiteherb::flung_at as white_herb_flung_at,
    whiteherb::queued_check as white_herb_queued_check,
};

use super::Hooks;

/// What an item does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "adrenalineorb" => adrenalineorb::HOOKS,
        "airballoon" => airballoon::HOOKS,
        "assaultvest" => assaultvest::HOOKS,
        "bigroot" => bigroot::HOOKS,
        "brightpowder" => brightpowder::HOOKS,
        "choiceband" => choiceband::HOOKS,
        "choicescarf" => choicescarf::HOOKS,
        "choicespecs" => choicespecs::HOOKS,
        "ejectbutton" => ejectbutton::HOOKS,
        "expertbelt" => expertbelt::HOOKS,
        "flameorb" => orbs::FLAME_ORB,
        "focusband" => focusband::HOOKS,
        "focussash" => focussash::HOOKS,
        "ironball" => ironball::HOOKS,
        "kingsrock" => kingsrock::HOOKS,
        "leek" => leek::HOOKS,
        "leftovers" => leftovers::HOOKS,
        "leppaberry" => leppaberry::HOOKS,
        "lifeorb" => lifeorb::HOOKS,
        "lightball" => lightball::HOOKS,
        "lightclay" => lightclay::HOOKS,
        "mentalherb" => mentalherb::HOOKS,
        "metronome" => metronome::HOOKS,
        "mirrorherb" => mirrorherb::HOOKS,
        "muscleband" => categoryboosters::MUSCLE_BAND,
        "normalgem" => normalgem::HOOKS,
        "oranberry" => oranberry::HOOKS,
        "quickclaw" => quickclaw::HOOKS,
        "redcard" => redcard::HOOKS,
        "rockyhelmet" => rockyhelmet::HOOKS,
        "scopelens" => scopelens::HOOKS,
        "shedshell" => shedshell::HOOKS,
        "shellbell" => shellbell::HOOKS,
        "sitrusberry" => sitrusberry::HOOKS,
        "toxicorb" => orbs::TOXIC_ORB,
        "weaknesspolicy" => weaknesspolicy::HOOKS,
        "whiteherb" => whiteherb::HOOKS,
        "widelens" => widelens::HOOKS,
        "wiseglasses" => categoryboosters::WISE_GLASSES,
        "zoomlens" => zoomlens::HOOKS,
        _ => {
            return resistberries::hooks(id)
                .or_else(|| cureberries::hooks(id))
                .or_else(|| megastones::hooks(id))
                .or_else(|| terrainseeds::hooks(id))
                .or_else(|| typeboosters::hooks(id));
        }
    })
}
