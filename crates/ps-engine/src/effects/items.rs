//! The items the engine has ported, one file each.

mod whiteherb;

use super::Hooks;

/// What an item does, or `None` if it isn't ported.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "whiteherb" => whiteherb::HOOKS,
        _ => return None,
    })
}
