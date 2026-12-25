//! The items the engine has ported, one file each, or one for a group that works the same
//! way, such as the berries that halve a hit of one type, or the Mega Stones.

mod airballoon;
mod assaultvest;
mod brightpowder;
mod charcoal;
mod choiceband;
mod choicescarf;
mod choicespecs;
mod focussash;
mod ironball;
mod kingsrock;
mod leftovers;
mod lifeorb;
mod lightclay;
mod megastones;
mod metronome;
mod normalgem;
mod quickclaw;
mod resistberries;
mod rockyhelmet;
mod scopelens;
mod shellbell;
mod silkscarf;
mod sitrusberry;
mod weaknesspolicy;
mod whiteherb;
mod widelens;

pub(crate) use ironball::makes_neutral;
pub(crate) use resistberries::halves_a_hit;

use super::Hooks;

/// What an item does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "airballoon" => airballoon::HOOKS,
        "assaultvest" => assaultvest::HOOKS,
        "brightpowder" => brightpowder::HOOKS,
        "charcoal" => charcoal::HOOKS,
        "choiceband" => choiceband::HOOKS,
        "choicescarf" => choicescarf::HOOKS,
        "choicespecs" => choicespecs::HOOKS,
        "focussash" => focussash::HOOKS,
        "ironball" => ironball::HOOKS,
        "kingsrock" => kingsrock::HOOKS,
        "leftovers" => leftovers::HOOKS,
        "lifeorb" => lifeorb::HOOKS,
        "metronome" => metronome::HOOKS,
        "lightclay" => lightclay::HOOKS,
        "normalgem" => normalgem::HOOKS,
        "quickclaw" => quickclaw::HOOKS,
        "rockyhelmet" => rockyhelmet::HOOKS,
        "scopelens" => scopelens::HOOKS,
        "shellbell" => shellbell::HOOKS,
        "silkscarf" => silkscarf::HOOKS,
        "sitrusberry" => sitrusberry::HOOKS,
        "weaknesspolicy" => weaknesspolicy::HOOKS,
        "whiteherb" => whiteherb::HOOKS,
        "widelens" => widelens::HOOKS,
        _ => return resistberries::hooks(id).or_else(|| megastones::hooks(id)),
    })
}
