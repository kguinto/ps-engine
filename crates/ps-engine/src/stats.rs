//! Champions' stats and PP.

use ps_data::{Move, Nature, StatIdExceptHp, StatsTable};

/// A Pokémon's stats, before anything in battle changes them. In Champions every
/// Pokémon is level 50 with perfect IVs, and a Stat Point adds one to a stat.
pub(crate) fn stats(base: &StatsTable, points: &StatsTable, nature: &Nature) -> StatsTable {
    // Showdown limits each stat's points to 255. A team that follows the rules has
    // at most 32.
    let total = |base: u16, points: u16| base + points.min(255);
    let stat = |id, base, points| {
        let stat = total(base, points) + 20;
        // With base stats up to 255, this stays inside 16 bits.
        if nature.plus == Some(id) {
            stat * 110 / 100
        } else if nature.minus == Some(id) {
            stat * 90 / 100
        } else {
            stat
        }
    };
    StatsTable {
        hp: total(base.hp, points.hp) + 75,
        atk: stat(StatIdExceptHp::Atk, base.atk, points.atk),
        def: stat(StatIdExceptHp::Def, base.def, points.def),
        spa: stat(StatIdExceptHp::Spa, base.spa, points.spa),
        spd: stat(StatIdExceptHp::Spd, base.spd, points.spd),
        spe: stat(StatIdExceptHp::Spe, base.spe, points.spe),
    }
}

/// How many times a move can be used.
pub(crate) fn max_pp(data: &Move) -> u8 {
    if data.no_pp_boosts == Some(true) {
        data.pp
    } else {
        (data.pp / 5 + 1) * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_has_whole_pp() {
        for versions in ps_data::data().moves.values() {
            for version in versions {
                let data = &version.data;
                assert!(
                    data.no_pp_boosts == Some(true) || (data.pp % 5 == 0 && data.pp <= 20),
                    "{} has {} PP",
                    data.name,
                    data.pp
                );
            }
        }
    }

    #[test]
    fn the_largest_stats_fit() {
        let all = |n| StatsTable {
            hp: n,
            atk: n,
            def: n,
            spa: n,
            spd: n,
            spe: n,
        };
        let with = |nature| stats(&all(255), &all(255), ps_data::latest().natures[nature]);
        let neutral = StatsTable {
            hp: 585,
            ..all(530)
        };
        assert_eq!(with("serious"), neutral);
        // Points past 255 don't count.
        let serious = ps_data::latest().natures["serious"];
        assert_eq!(stats(&all(255), &all(u16::MAX), serious), neutral);
        assert_eq!(
            with("adamant"),
            StatsTable {
                atk: 583,
                spa: 477,
                ..neutral
            }
        );
        assert_eq!(
            with("timid"),
            StatsTable {
                spe: 583,
                atk: 477,
                ..neutral
            }
        );
    }
}
