//! Reflect, Light Screen and Aurora Veil in the damage calculation: their
//! `onAnyModifyDamage`, one of the final modifiers (`final_modifiers.rs`). Each is a
//! condition on a side, which Showdown sorts with a Speed of 0, so it comes after every
//! Pokémon's effects at the same priority, or before them under Trick Room, where their
//! speeds are negative. The hook tables are in the moves' files (`moves/reflect.rs`,
//! `moves/lightscreen.rs`, `moves/auroraveil.rs`).
//!
//! Aurora Veil weakens attacks of both kinds, but not one that Reflect or Light Screen on
//! the same side weakens already, so the two never stack.

use ps_data::MoveCategory;

use super::{Hit, Landed};
use crate::GameType;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::trace::Bearer;

/// What a screen on `holder`, a side, does to a hit from someone else on that side,
/// against attacks of `category`: Reflect physical ones, Light Screen special ones,
/// unless it's a critical hit or the move gets through, as its user's Infiltrator makes it
/// (`effects/abilities/infiltrator.rs`). It's ×2732/4096 in doubles and half in singles.
/// Every side's screens are asked (`final_modifiers.rs`), and each checks the target is
/// on its side, as Showdown's does.
pub(crate) fn weaken(
    battle: &Battle<'_>,
    holder: Bearer,
    hit: &Hit<'_>,
    landed: Landed,
    category: MoveCategory,
) -> Option<Modifier> {
    if hit.usable.category != category {
        return None;
    }
    weakened(battle, holder, hit, landed)
}

/// What Aurora Veil on `holder`, a side, does to a hit from someone else on that side:
/// as a screen does, for attacks of either kind, unless the side's Reflect or Light
/// Screen weakens the hit already.
pub(crate) fn veil(
    battle: &Battle<'_>,
    holder: Bearer,
    hit: &Hit<'_>,
    landed: Landed,
) -> Option<Modifier> {
    let side = battle.state.side(hit.target.side).conditions();
    let screened = match hit.usable.category {
        MoveCategory::Physical => side.contains("reflect"),
        MoveCategory::Special => side.contains("lightscreen"),
        MoveCategory::Status => false,
    };
    if screened {
        return None;
    }
    weakened(battle, holder, hit, landed)
}

/// How a condition on `holder`, a side, weakens a hit from someone else on that side,
/// unless it's a critical hit or the move gets through: ×2732/4096 in doubles, half in
/// singles.
fn weakened(
    battle: &Battle<'_>,
    holder: Bearer,
    hit: &Hit<'_>,
    landed: Landed,
) -> Option<Modifier> {
    let on_its_side = holder == Bearer::Side(hit.target.side);
    if !on_its_side || hit.user == hit.target || landed.crit || battle.move_infiltrates() {
        return None;
    }
    Some(match battle.state.game_type() {
        GameType::Doubles => Modifier::of(2732),
        GameType::Singles => Modifier::HALF,
    })
}
