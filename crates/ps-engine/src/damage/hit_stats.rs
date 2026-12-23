//! The stats a hit uses: which the attacker attacks with and which the target defends
//! with, and their values at a stage, before effects change them.
//!
//! A physical move uses Attack against Defense and a special one Special Attack against
//! Special Defense, unless its data names others, as Body Press's attacks with Defense
//! and Psyshock's hits Defense. Wonder Room swaps Defense and Special Defense
//! (`moves/wonderroom.rs`) in two places, as Showdown does:
//!
//! - every Pokémon's values of the two, though not their stages, as Showdown's
//!   `calculateStat` does;
//! - a move that attacks with a defending stat attacks with the other, stages and all,
//!   as Showdown's `getDamage` does.
//!
//! So Body Press, under Wonder Room, attacks with Special Defense's stage and, by the
//! first swap, Defense's value again. That's intended: it's what Showdown does.

use ps_data::{MoveCategory, StatIdExceptHp};

use super::Hit;
use crate::battle::Battle;
use crate::moves::wonderroom;
use crate::speed::staged;
use crate::{BoostStat, PokemonId};

/// The stat a hit attacks with, by its data, before Wonder Room.
fn listed_attacking(hit: &Hit<'_>) -> StatIdExceptHp {
    let data = hit.usable.data;
    data.override_offensive_stat
        .unwrap_or(if data.category == MoveCategory::Physical {
            StatIdExceptHp::Atk
        } else {
            StatIdExceptHp::Spa
        })
}

/// The stat a hit attacks with. Under Wonder Room, a move that attacks with a defending
/// stat attacks with the other.
pub(super) fn attacking(battle: &Battle<'_>, hit: &Hit<'_>) -> StatIdExceptHp {
    let stat = listed_attacking(hit);
    if hit.usable.data.override_offensive_stat.is_some() && wonderroom::on(battle) {
        wonderroom::swapped(stat)
    } else {
        stat
    }
}

/// The stat a hit's target defends with.
pub(super) fn defending(hit: &Hit<'_>) -> StatIdExceptHp {
    let data = hit.usable.data;
    data.override_defensive_stat
        .unwrap_or(if data.category == MoveCategory::Physical {
            StatIdExceptHp::Def
        } else {
            StatIdExceptHp::Spd
        })
}

/// A Pokémon's stat at a stage, as Showdown's `calculateStat`, which confusion's hit on
/// its holder uses too. Wonder Room swaps the defending stats' values, though not their
/// stages.
pub(crate) fn stat_at(battle: &Battle<'_>, id: PokemonId, stat: StatIdExceptHp, stage: i8) -> u32 {
    let table = battle.state.pokemon(id).stats();
    let stat = if wonderroom::on(battle) {
        wonderroom::swapped(stat)
    } else {
        stat
    };
    let value = match stat {
        StatIdExceptHp::Atk => table.atk,
        StatIdExceptHp::Def => table.def,
        StatIdExceptHp::Spa => table.spa,
        StatIdExceptHp::Spd => table.spd,
        StatIdExceptHp::Spe => table.spe,
    };
    let staged = staged(i32::from(value), i32::from(stage));
    u32::try_from(staged).expect("stats aren't negative")
}

/// The stage that goes with a stat.
pub(super) const fn boost_stat(stat: StatIdExceptHp) -> BoostStat {
    match stat {
        StatIdExceptHp::Atk => BoostStat::Atk,
        StatIdExceptHp::Def => BoostStat::Def,
        StatIdExceptHp::Spa => BoostStat::Spa,
        StatIdExceptHp::Spd => BoostStat::Spd,
        StatIdExceptHp::Spe => BoostStat::Spe,
    }
}
