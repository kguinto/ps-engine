//! One example of every variant of the `#[non_exhaustive]` enums that code outside the
//! crate words without a catch-all: [`changes`] for [`Change`] and [`tags`] for [`Tag`].
//!
//! Outside the crate, a match on those enums needs a catch-all, so the compiler no longer
//! says when a new variant goes unhandled there. The parity checker's tests run each of
//! these examples through its own wording instead, and fail if one falls through to its
//! catch-all.
//!
//! The lists can't drift: this module's tests read the enums' source and fail unless
//! every variant declared there has exactly one example here. They read the source
//! because Rust has no stable way to count an enum's variants.
//!
//! Only built with the `variant-examples` feature, which the parity checker turns on for
//! its tests, so it isn't part of the engine's interface otherwise. The examples' values
//! mean nothing: each is just some valid value of its variant.

use crate::attacked_by::Attacker;
use crate::conditions::{Burn, ConditionValue, StartOrder, Status};
use crate::copied_boosts::ItemState;
use crate::current_ability_state::CurrentAbilityState;
use crate::last_move::MoveUsed;
use crate::per_battle_ability_state::PerBattleAbilityState;
use crate::pokemon::{FormeLasts, Trapping, Unseen};
use crate::pokemon_types::TypeChange;
use crate::reveal::Revealed;
use crate::trace::{ConditionChange, Holder, OrderOf};
use crate::{
    AbilityId, BoostStat, Change, Effect, ItemHistory, ItemId, MoveId, MoveSlot, PokemonId,
    PokemonRef, Position, SideId, SpeciesId, StatsTable, StatusId, Tag, TurnHistory, TypeName,
};

/// One [`Change`] of every kind, in the order the enum declares them.
///
/// # Panics
///
/// Never: the ids it names are all in the game data.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one example for each kind of change")]
pub fn changes() -> Vec<Change> {
    let pokemon = PokemonRef {
        id: PokemonId {
            side: SideId::P1,
            index: 0,
        },
        looks_like: PokemonId {
            side: SideId::P1,
            index: 0,
        },
        species: SpeciesId::new("garchomp").expect("Garchomp is in the data"),
        position: Some(Position::P1A),
    };
    let foe = PokemonRef {
        id: PokemonId {
            side: SideId::P2,
            index: 0,
        },
        looks_like: PokemonId {
            side: SideId::P2,
            index: 0,
        },
        ..pokemon
    };
    let close_combat = MoveId::new("closecombat").expect("Close Combat is in the data");
    let ability = AbilityId::new("roughskin").expect("Rough Skin is in the data");
    let item = ItemId::new("leftovers").expect("Leftovers is in the data");
    let stats = StatsTable {
        hp: 1,
        atk: 1,
        def: 1,
        spa: 1,
        spd: 1,
        spe: 1,
    };
    vec![
        Change::Boost {
            pokemon,
            stat: BoostStat::Atk,
            from: 0,
            to: 1,
        },
        Change::Hp {
            pokemon,
            from: 2,
            to: 1,
        },
        Change::Pp {
            pokemon,
            id: close_combat,
            from: 2,
            to: 1,
        },
        Change::Status {
            pokemon,
            status: StatusId::Brn,
            state: Status::Burn(Burn::default()),
        },
        Change::StatusCured {
            pokemon,
            status: StatusId::Brn,
        },
        Change::Fainted { pokemon },
        Change::Dragged {
            out: pokemon,
            came_in: foe,
        },
        Change::Ability {
            pokemon,
            from: ability,
            to: ability,
        },
        Change::ItemUsedUp { pokemon, item },
        Change::Condition {
            on: Holder::Pokemon(pokemon),
            effect: Effect::Move(close_combat),
            what: ConditionChange::Started,
            left: None,
            order: StartOrder::NONE,
            state: ConditionValue::Status(Status::Burn(Burn::default())),
        },
        Change::MarkedFainted {
            pokemon,
            marked: true,
        },
        Change::Switched {
            out: pokemon,
            came_in: foe,
        },
        Change::LeftField { pokemon },
        Change::OffFieldInSlot { pokemon },
        Change::Lineup {
            side: SideId::P1,
            lineup: vec![0],
        },
        Change::Transformed {
            pokemon,
            moves: vec![MoveSlot {
                id: close_combat,
                pp: 5,
                max_pp: 5,
                disabled: false,
                hidden: false,
                used: false,
            }],
        },
        Change::Forme {
            pokemon,
            species: pokemon.species,
            types: vec![TypeName::Dragon],
            stats,
            base_ability: ability,
            lasts: FormeLasts::RestOfBattle,
        },
        Change::Types {
            pokemon,
            from: TypeChange::default(),
            to: TypeChange::default(),
        },
        Change::CanMega { pokemon, to: None },
        Change::CurrentAbilityState {
            pokemon,
            from: CurrentAbilityState::None,
            to: CurrentAbilityState::None,
        },
        Change::ItemState {
            pokemon,
            from: ItemState::default(),
            to: ItemState::default(),
        },
        Change::ItemLost { pokemon, item },
        Change::ItemSet {
            pokemon,
            from: None,
            to: Some(item),
        },
        Change::ItemHistory {
            pokemon,
            from: ItemHistory::default(),
            to: ItemHistory::default(),
        },
        Change::PerBattleAbilityState {
            pokemon,
            from: PerBattleAbilityState::default(),
            to: PerBattleAbilityState::default(),
        },
        Change::StartOrder {
            pokemon,
            of: OrderOf::Ability,
            from: StartOrder::NONE,
            to: StartOrder::NONE,
        },
        Change::Numbered {
            order: StartOrder::NONE,
        },
        Change::RecordedSpeed {
            pokemon,
            from: 1,
            to: 2,
        },
        Change::StoredStats {
            pokemon,
            from: stats,
            to: stats,
        },
        Change::LastMove {
            pokemon,
            from: None,
            to: Some(close_combat),
        },
        Change::LastMoveUsed {
            pokemon,
            from: None,
            to: Some(MoveUsed {
                id: close_combat,
                kind: Some(TypeName::Fighting),
            }),
        },
        Change::LastMoveTarget {
            pokemon,
            from: None,
            to: Some(Position::P2A),
        },
        Change::BattleLastMove {
            from: None,
            to: Some(close_combat),
        },
        Change::TurnHistory {
            pokemon,
            from: TurnHistory::default(),
            to: TurnHistory::default(),
        },
        Change::TimesAttacked {
            pokemon,
            from: 0,
            to: 1,
        },
        Change::ActiveTurns {
            pokemon,
            from: 0,
            to: 1,
        },
        Change::ActiveMoveActions {
            pokemon,
            from: 0,
            to: 1,
        },
        Change::MoveUsed {
            pokemon,
            id: close_combat,
            used: true,
        },
        Change::Disabled {
            pokemon,
            id: close_combat,
            disabled: true,
            hidden: false,
        },
        Change::Trapped {
            pokemon,
            from: Trapping::default(),
            to: Trapping::default(),
        },
        Change::Unseen {
            pokemon,
            from: Unseen::default(),
            to: Unseen::default(),
        },
        Change::AttackedBy {
            pokemon,
            attackers: vec![Attacker {
                source: foe.id,
                position: Position::P2A,
                damage: 1,
                this_turn: true,
            }],
        },
        Change::Revealed {
            side: SideId::P1,
            revealed: Revealed::default(),
        },
    ]
}

/// Every [`Tag`], in the order the enum declares them.
#[must_use]
pub fn tags() -> Vec<Tag> {
    vec![
        Tag::From,
        Tag::Of,
        Tag::Silent,
        Tag::Still,
        Tag::Miss,
        Tag::NoTarget,
        Tag::Anim,
        Tag::Spread,
        Tag::Upkeep,
        Tag::Msg,
        Tag::Eat,
        Tag::Weaken,
        Tag::Broken,
        Tag::Fatigue,
        Tag::Wisher,
        Tag::PartiallyTrapped,
        Tag::Damage,
        Tag::Interrupt,
        Tag::Ohko,
        Tag::Move,
        Tag::Premajor,
        Tag::Weak,
        Tag::Ability,
    ]
}

#[cfg(test)]
mod tests {
    use std::fmt::Debug;

    use super::*;

    /// The names of the variants `header` declares in `source`, which rustfmt lays out
    /// one to a line, indented once: lines indented further are their fields, and doc
    /// comments and attributes don't start with a capital.
    fn declared(source: &'static str, header: &str) -> Vec<&'static str> {
        let (_, body) = source
            .split_once(header)
            .unwrap_or_else(|| panic!("`{header}` is in the source"));
        body.lines()
            .take_while(|line| *line != "}")
            .filter_map(|line| line.strip_prefix("    "))
            .filter(|line| line.starts_with(|c: char| c.is_ascii_uppercase()))
            .map(variant_name)
            .collect()
    }

    /// A variant's name: the start of its declaration, or of its `Debug` output.
    fn variant_name(text: &str) -> &str {
        let end = text
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(text.len());
        &text[..end]
    }

    fn assert_one_each<T: Debug>(examples: &[T], declared: &[&str]) {
        let examples: Vec<String> = examples
            .iter()
            .map(|example| variant_name(&format!("{example:?}")).to_owned())
            .collect();
        assert!(!declared.is_empty(), "the source declares variants");
        assert_eq!(examples, declared, "one example of each variant, in order");
    }

    #[test]
    fn every_change_has_one_example() {
        let source = include_str!("trace/change.rs");
        assert_one_each(&changes(), &declared(source, "pub enum Change {"));
    }

    #[test]
    fn every_tag_is_listed() {
        let source = include_str!("log.rs");
        assert_one_each(&tags(), &declared(source, "pub enum Tag {"));
    }
}
