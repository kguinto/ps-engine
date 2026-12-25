//! Not an ability: what Aerilate, Pixilate, Refrigerate and Dragonize share. Each turns
//! its holder's Normal moves into a type of its own as they're used (`onModifyType`, at
//! priority -1, in `modify_type.rs`), status moves too, and marks the move as changed by
//! it (Showdown's `typeChangerBoosted`, kept as [`Usable::type_changer`]). A move so
//! marked has its power multiplied by 4915/4096 (`onBasePower`, at priority 23).
//!
//! The moves whose own `onModifyType` picks their type keep Normal, as Showdown's
//! `noModifyType` lists them: Judgment, Multi-Attack, Natural Gift, Revelation Dance,
//! Techno Blast, Terrain Pulse and Weather Ball. Showdown's exceptions for Z-Moves, Max
//! Moves and a Terastallized user's Tera Blast can't arise in Champions. Struggle is
//! typeless by then, so it stays so.

use crate::AbilityId;
use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::damage::Hit;
use crate::moves::Usable;

/// Showdown's `onModifyTypePriority` for each of them.
pub(super) const MODIFY_TYPE_PRIORITY: i8 = -1;

/// Showdown's `onBasePowerPriority` for each of them.
pub(super) const BASE_POWER_PRIORITY: i8 = 23;

/// The moves whose type none of them changes: Showdown's `noModifyType`.
const KEEP_TYPE: [&str; 7] = [
    "judgment",
    "multiattack",
    "naturalgift",
    "revelationdance",
    "technoblast",
    "terrainpulse",
    "weatherball",
];

/// The ability's `onModifyType`: a Normal move becomes of type `to`, marked as changed
/// by `ability`.
pub(super) fn change_normal(usable: &mut Usable, ability: &str, to: TypeName) {
    if usable.kind != Some(TypeName::Normal) || KEEP_TYPE.contains(&usable.id.as_str()) {
        return;
    }
    usable.kind = Some(to);
    usable.type_changer = Some(AbilityId::new(ability).expect("an ability"));
}

/// The ability's `onBasePower`: about a fifth more power for a move whose type it
/// changed.
pub(super) fn boost(hit: &Hit<'_>, ability: &str) -> Option<Modifier> {
    hit.usable
        .type_changer
        .is_some_and(|changer| changer.as_str() == ability)
        .then_some(Modifier::of(4915))
}
