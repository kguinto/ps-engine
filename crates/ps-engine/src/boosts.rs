//! Stat stages: how far each stat has been raised or lowered in battle, from -6 to 6.

use serde::{Deserialize, Serialize};

use crate::BoostStat;

/// A Pokémon's stat stages. Each is from -6 to 6, and 0 means unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boosts {
    /// Attack.
    pub atk: i8,
    /// Defense.
    pub def: i8,
    /// Special Attack.
    pub spa: i8,
    /// Special Defense.
    pub spd: i8,
    /// Speed.
    pub spe: i8,
    /// Accuracy.
    pub accuracy: i8,
    /// Evasion.
    pub evasion: i8,
}

impl Boosts {
    /// Every stat, in Showdown's order.
    pub const STATS: [BoostStat; 7] = [
        BoostStat::Atk,
        BoostStat::Def,
        BoostStat::Spa,
        BoostStat::Spd,
        BoostStat::Spe,
        BoostStat::Accuracy,
        BoostStat::Evasion,
    ];

    /// One stat's stage.
    #[must_use]
    pub const fn get(&self, stat: BoostStat) -> i8 {
        match stat {
            BoostStat::Atk => self.atk,
            BoostStat::Def => self.def,
            BoostStat::Spa => self.spa,
            BoostStat::Spd => self.spd,
            BoostStat::Spe => self.spe,
            BoostStat::Accuracy => self.accuracy,
            BoostStat::Evasion => self.evasion,
        }
    }

    pub(crate) const fn set(&mut self, stat: BoostStat, stage: i8) {
        let slot = match stat {
            BoostStat::Atk => &mut self.atk,
            BoostStat::Def => &mut self.def,
            BoostStat::Spa => &mut self.spa,
            BoostStat::Spd => &mut self.spd,
            BoostStat::Spe => &mut self.spe,
            BoostStat::Accuracy => &mut self.accuracy,
            BoostStat::Evasion => &mut self.evasion,
        };
        *slot = stage;
    }

    /// The stats that aren't at 0, with their stages.
    pub fn changed(&self) -> impl Iterator<Item = (BoostStat, i8)> + '_ {
        Self::STATS
            .into_iter()
            .map(|stat| (stat, self.get(stat)))
            .filter(|(_, stage)| *stage != 0)
    }
}
