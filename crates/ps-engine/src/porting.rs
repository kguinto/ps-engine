//! How far the engine has ported each effect that Showdown has code for, so that progress
//! can be counted.
//!
//! The effects are those in `effects-with-code.txt` (`effects_with_code.rs`). An ability or
//! an item is ported if it has a file under `effects/`, and quiet if it's in `effects.rs`'s
//! list of those with nothing to do yet. A move is ported if it has a file under `moves/`.
//! A condition is ported if one of the kinds of condition has it (`conditions/`). Anything
//! else is unported: a battle that reaches it stops with an error naming it.
//!
//! This only reports what the engine already decides elsewhere. It decides nothing.

use serde::{Deserialize, Serialize};

use crate::conditions::{
    ConditionKind, FutureMove, SlotCondition, Stall, Status, Volatile, Weather,
};
use crate::effects_with_code::listed;
use crate::{
    AbilityId, Burn, ChoiceLock, Confusion, Effect, Flinch, Gem, ItemId, MoveId, MustRecharge,
    Paralysis, PartiallyTrapped, PokemonId, Position, SideId, Sleep, Slot, Toxic, Trapped,
    TwoTurnMove,
};

/// How far the engine has an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Porting {
    /// The engine does what it does.
    Ported,
    /// Its code in Showdown can't do anything yet in the battles the engine can play, so
    /// the engine needs nothing for it.
    Quiet,
    /// A battle that reaches it stops, naming it.
    Unported,
}

impl Porting {
    /// The word for it, such as `quiet`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ported => "ported",
            Self::Quiet => "quiet",
            Self::Unported => "unported",
        }
    }
}

/// Every effect that Showdown has code for, as `kind:id` such as `item:leftovers`, in
/// order, with how far the engine has it.
pub fn effects_with_code() -> impl Iterator<Item = (&'static str, Porting)> {
    listed().iter().map(|&effect| (effect, porting(effect)))
}

/// How far the engine has one effect, named `kind:id`.
fn porting(effect: &str) -> Porting {
    let (kind, id) = effect.split_once(':').unwrap_or(("", effect));
    let effect = match kind {
        "ability" => AbilityId::new(id).map(Effect::Ability),
        "item" => ItemId::new(id).map(Effect::Item),
        "move" => MoveId::new(id).map(Effect::Move),
        _ => None,
    };
    match effect {
        Some(Effect::Ability(id)) => crate::effects::ability_porting(id),
        Some(Effect::Item(id)) => crate::effects::item_porting(id),
        Some(Effect::Move(id)) if crate::moves::is_ported(id) => Porting::Ported,
        None if kind == "condition" && conditions().contains(&id) => Porting::Ported,
        _ => Porting::Unported,
    }
}

/// The ids of every condition one of the kinds has, of those that are conditions in
/// Showdown rather than a move's. A condition named after the move that makes it, such as
/// Tailwind, is counted with the move.
fn conditions() -> [&'static str; 18] {
    let lock = ChoiceLock {
        move_id: MoveId::new("closecombat").expect("Close Combat is a move"),
    };
    let holder = PokemonId {
        side: SideId::P1,
        index: 0,
    };
    [
        Weather::RainDance.id(),
        Weather::SunnyDay.id(),
        Weather::Sandstorm.id(),
        Weather::Snowscape.id(),
        Volatile::ChoiceLock(lock).id(),
        Volatile::Confusion(Confusion { time: 0 }).id(),
        Volatile::Flinch(Flinch {}).id(),
        Volatile::Gem(Gem {}).id(),
        Volatile::MustRecharge(MustRecharge {}).id(),
        Volatile::Stall(Stall { counter: 3 }).id(),
        Volatile::PartiallyTrapped(PartiallyTrapped {
            source: holder,
            by_move: lock.move_id,
            divisor: 8,
        })
        .id(),
        Volatile::Trapped(Trapped { source: holder }).id(),
        Volatile::TwoTurnMove(TwoTurnMove {
            move_id: lock.move_id,
            target: None,
        })
        .id(),
        Status::Burn(Burn {}).id(),
        Status::Paralysis(Paralysis {}).id(),
        Status::Sleep(Sleep::default()).id(),
        Status::Toxic(Toxic::default()).id(),
        SlotCondition::FutureMove(FutureMove {
            source: PokemonId {
                side: SideId::P1,
                index: 0,
            },
            source_slot: Position::new(SideId::P1, Slot::A),
            ending_turn: 0,
        })
        .id(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(effect: &str) -> Porting {
        effects_with_code()
            .find(|(name, _)| *name == effect)
            .unwrap_or_else(|| panic!("{effect} isn't listed"))
            .1
    }

    #[test]
    fn each_kind_is_ported_quiet_or_unported() {
        assert_eq!(of("ability:drizzle"), Porting::Ported);
        assert_eq!(of("ability:levitate"), Porting::Quiet);
        assert_eq!(of("item:lifeorb"), Porting::Ported);
        assert_eq!(of("item:mentalherb"), Porting::Unported);
        assert_eq!(of("item:heatrock"), Porting::Quiet);
        assert_eq!(of("move:tailwind"), Porting::Ported);
        assert_eq!(of("move:protect"), Porting::Ported);
        assert_eq!(of("move:transform"), Porting::Unported);
        assert_eq!(of("condition:par"), Porting::Ported);
        assert_eq!(of("condition:brn"), Porting::Ported);
        assert_eq!(of("condition:frz"), Porting::Unported);
        assert_eq!(effects_with_code().count(), listed().len());
    }

    #[test]
    fn every_ported_condition_is_one_showdown_has_code_for() {
        for id in conditions() {
            assert_eq!(of(&format!("condition:{id}")), Porting::Ported, "{id}");
        }
    }

    /// Every kind's conditions that aren't named after a move. A new one has to be added
    /// to [`conditions`], or it's counted as unported.
    #[test]
    fn every_condition_of_its_own_is_counted() {
        let listed: Vec<_> = listed()
            .iter()
            .filter_map(|effect| effect.strip_prefix("condition:"))
            .collect();
        for id in [
            "raindance",
            "choicelock",
            "confusion",
            "flinch",
            "gem",
            "mustrecharge",
            "partiallytrapped",
            "trapped",
            "brn",
            "par",
            "slp",
            "tox",
        ] {
            assert!(listed.contains(&id) && conditions().contains(&id), "{id}");
        }
        // Named after the moves that make them.
        for id in ["tailwind", "trickroom", "helpinghand", "electricterrain"] {
            assert!(!listed.contains(&id), "{id}");
        }
    }
}
