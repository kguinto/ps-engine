//! Who has attacked a Pokémon, and for how much: Showdown's `attackedBy`, which
//! Comeuppance and Metal Burst read (`moves/comeuppance.rs`), and which makes a
//! Pokémon's types known to its foes as the next turn starts (`set_type.rs`).
//!
//! Once an attack's hits are over, each target it reached on its last hit, other than its
//! user, keeps a record of it: who used it, from which position, the HP that hit took,
//! even 0, and that it was this turn (Showdown's `gotAttacked`). Records stay in the
//! order they were made, and the last one from a foe is the one that counts (Showdown's
//! `getLastDamagedBy`). A hit that a substitute took, or that failed against a target,
//! leaves no record, and neither does an attack whose last hit affected nobody, as when
//! a later hit finds every target immune.
//!
//! As each turn ends, Showdown keeps the records of attackers still on the field, no
//! longer marked as this turn's, and drops the rest (`endTurn`). A Pokémon loses all of
//! its records when it leaves the field or faints (`Pokemon::leave_field`).
//!
//! Showdown keeps a record for a status move too, with no damage, at each target it did
//! something to, once it has acted on all of them (`status_move.rs`): an ally's Helping
//! Hand leaves one, and a Growl that lowered no stat doesn't. `getLastDamagedBy` passes
//! over those, and Avalanche's check of damage taken can't count them, but any record
//! makes the Pokémon's types known.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::{PokemonId, Position};

/// One attack on a Pokémon: one of Showdown's `Attacker` records with a number for its
/// damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Attacker {
    /// Who used the attack.
    pub source: PokemonId,
    /// Where they were when it hit, which Comeuppance aims back at.
    pub position: Position,
    /// The HP its last hit took.
    pub damage: u32,
    /// Whether it was this turn.
    pub this_turn: bool,
    /// Whether it was a status move, which Showdown records with no number of HP
    /// (`damageValue`), so that `getLastDamagedBy` passes over it. Its `damage` is 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub status_move: bool,
}

impl Battle<'_> {
    /// Records that `source` hurt `target` by `damage` HP with an attack's last hit, as
    /// Showdown's `gotAttacked`.
    pub(crate) fn record_attack(&mut self, target: PokemonId, source: PokemonId, damage: u32) {
        self.push_attacker(target, source, damage, false);
    }

    /// Records that `source` used a status move that did something to `target`, as
    /// Showdown's `gotAttacked` with no number of HP.
    pub(crate) fn record_status_move(&mut self, target: PokemonId, source: PokemonId) {
        self.push_attacker(target, source, 0, true);
    }

    fn push_attacker(
        &mut self,
        target: PokemonId,
        source: PokemonId,
        damage: u32,
        status_move: bool,
    ) {
        let Some(position) = self.state.position(source) else {
            return;
        };
        let attacker = Attacker {
            source,
            position,
            damage,
            this_turn: true,
            status_move,
        };
        let mut attackers = self.state.pokemon(target).attacked_by().to_vec();
        attackers.push(attacker);
        self.write_attacked_by(target, attackers);
    }

    /// The last attack on a Pokémon by a foe, of any turn, as Showdown's
    /// `getLastDamagedBy(true)`, passing over status moves.
    pub(crate) fn last_damaged_by(&self, pokemon: PokemonId) -> Option<Attacker> {
        self.state
            .pokemon(pokemon)
            .attacked_by()
            .iter()
            .rev()
            .find(|attacker| attacker.source.side != pokemon.side && !attacker.status_move)
            .copied()
    }

    /// As a turn ends: keeps the records of a Pokémon's attackers still on the field and
    /// not fainted, as from an earlier turn, and drops the rest.
    pub(crate) fn age_attacks(&mut self, pokemon: PokemonId) {
        let mut records = self.state.pokemon(pokemon).attacked_by().to_vec();
        records.retain(|attacker| {
            self.state.position(attacker.source).is_some() && !self.fainted(attacker.source)
        });
        for attacker in &mut records {
            attacker.this_turn = false;
        }
        self.write_attacked_by(pokemon, records);
    }
}

#[cfg(test)]
mod tests {
    use crate::battle::Battle;
    use crate::{Position, Rolls, sample_battle};

    // Comeuppance after a foe's status move, then its attack: no Champions scenario
    // shows the first part, since the move fails then.
    #[test]
    fn the_last_damage_passes_over_status_moves() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let at = |position| state.at(position).expect("on the field");
        let (target, foe) = (at(Position::P1A), at(Position::P2A));
        battle.record_status_move(target, foe);
        assert_eq!(battle.last_damaged_by(target), None);
        assert_eq!(battle.state.pokemon(target).attacked_by().len(), 1);
        battle.record_attack(target, foe, 12);
        battle.record_status_move(target, foe);
        let last = battle
            .last_damaged_by(target)
            .expect("a record with damage");
        assert_eq!((last.damage, last.status_move), (12, false));
    }
}
