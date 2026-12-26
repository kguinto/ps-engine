//! The stat changes a move's data asks for, in the order Showdown makes them, which the
//! log shows: ps-data's usual order of stats, except for the few moves whose data lists
//! them in another ([`LISTED_ORDER`]).

use ps_data::{BoostsTable, Move};

use crate::BoostStat;

/// Moves whose data lists the stats they change in an order other than ps-data's.
/// Showdown changes them in the order it lists them, which the log shows.
const LISTED_ORDER: [(&str, &[BoostStat]); 2] = [
    (
        "shellsmash",
        &[
            BoostStat::Def,
            BoostStat::Spd,
            BoostStat::Atk,
            BoostStat::Spa,
            BoostStat::Spe,
        ],
    ),
    ("shiftgear", &[BoostStat::Spe, BoostStat::Atk]),
];

/// The stat changes in a move's data, in the order Showdown makes them.
pub(crate) fn boosts(data: &Move) -> Vec<(BoostStat, i8)> {
    data.boosts
        .as_ref()
        .map(|table| changes(table, &ps_data::to_id(&data.name)))
        .unwrap_or_default()
}

/// The stat changes in a table from a move's data, in the order Showdown makes them:
/// the order its data lists them, which is Showdown's usual order unless the move is
/// in [`LISTED_ORDER`].
pub(crate) fn changes(table: &BoostsTable, id: &str) -> Vec<(BoostStat, i8)> {
    let stage = |stat| match stat {
        BoostStat::Atk => table.atk,
        BoostStat::Def => table.def,
        BoostStat::Spa => table.spa,
        BoostStat::Spd => table.spd,
        BoostStat::Spe => table.spe,
        BoostStat::Accuracy => table.accuracy,
        BoostStat::Evasion => table.evasion,
    };
    let order = LISTED_ORDER
        .iter()
        .find(|(listed, _)| *listed == id)
        .map_or(&crate::Boosts::STATS[..], |(_, order)| order);
    order
        .iter()
        .filter_map(|&stat| stage(stat).map(|change| (stat, change)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_orders_have_every_stat_the_data_has() {
        let patch = ps_data::latest();
        for (id, order) in LISTED_ORDER {
            let data = patch.moves[id];
            let table = data.boosts.as_ref().unwrap();
            let count = [
                table.atk,
                table.def,
                table.spa,
                table.spd,
                table.spe,
                table.accuracy,
                table.evasion,
            ]
            .iter()
            .flatten()
            .count();
            assert_eq!(boosts(data).len(), count, "{id}");
            assert_eq!(order.len(), count, "{id}");
        }
    }
}
