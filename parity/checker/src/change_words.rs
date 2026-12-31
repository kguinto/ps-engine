//! The names the viewer gives effects, holders and changes: `ability:intimidate`, `p1a`,
//! and what a change says in a few words.
//!
//! A change is worded as who it's about and what happened, so a line can give them as
//! fields of their own (`wording.rs` has the line format). [`change_words`] names every
//! [`Change`]. The enum is `#[non_exhaustive]`, so its match needs a catch-all, which
//! words a change it doesn't know by its `Debug` output; the tests make sure none falls
//! through to it, by wording one change of every kind from the engine's
//! `variant-examples` feature.
//! [`engine_events`](crate::engine_events) uses the names to turn the engine's trace into
//! the viewer's events.

use ps_engine::{
    Change, ConditionChange, Effect, Holder, ItemId, PerBattleAbilityState, PokemonRef, StatsTable,
};

use crate::showdown::log::stat_name;

/// An effect as coverage names it: `ability:intimidate`.
#[must_use]
pub fn effect_name(effect: Effect) -> String {
    let kind = match effect {
        Effect::Move(_) => "move",
        Effect::Ability(_) => "ability",
        Effect::Item(_) => "item",
        Effect::Condition(_) => "condition",
    };
    format!("{kind}:{}", effect.name())
}

/// Where a holder is: `p1a`, or `p1` for a side or a Pokémon off the field.
#[must_use]
pub fn holder_name(holder: &Holder) -> Option<String> {
    match holder {
        Holder::Pokemon(pokemon) => Some(pokemon.position.map_or_else(
            || pokemon.looks_like.side.to_string(),
            |position| position.to_string(),
        )),
        Holder::Side(side) => Some(side.to_string()),
        Holder::Slot(position) => Some(position.to_string()),
        // The whole field has no place, nor does a kind of holder added later.
        _ => None,
    }
}

/// A change, as who it's about and what happened: `p2a`, `atk 0 → -1`. A change about a
/// side says `p1`, and one about no one in particular, `field`.
///
/// A kind of change the checker doesn't know yet is worded by its `Debug` output, about
/// no one; the tests fail if there is one.
#[must_use]
pub fn change_words(change: &Change) -> (String, String) {
    known_change_words(change).unwrap_or_else(|| (String::new(), format!("{change:?}")))
}

/// What [`change_words`] says, or `None` for a kind of change it doesn't word yet.
#[allow(clippy::too_many_lines, reason = "one arm for each kind of change")]
fn known_change_words(change: &Change) -> Option<(String, String)> {
    let who = |pokemon: &PokemonRef| holder_name(&Holder::Pokemon(*pokemon)).unwrap_or_default();
    let move_or_none =
        |id: Option<ps_engine::MoveId>| id.map_or("none".to_owned(), |id| id.to_string());
    Some(match change {
        Change::Boost {
            pokemon,
            stat,
            from,
            to,
        } => (who(pokemon), format!("{} {from} → {to}", stat_name(*stat))),
        Change::Hp { pokemon, from, to } => (who(pokemon), format!("HP {from} → {to}")),
        Change::Pp {
            pokemon,
            id,
            from,
            to,
        } => (who(pokemon), format!("{id} PP {from} → {to}")),
        Change::Ability { pokemon, from, to } => (who(pokemon), format!("ability {from} → {to}")),
        Change::ItemUsedUp { pokemon, item } => (who(pokemon), format!("used up {item}")),
        Change::Status {
            pokemon, status, ..
        } => (who(pokemon), format!("status {status:?}")),
        Change::StatusCured { pokemon, status } => {
            (who(pokemon), format!("status {status:?} cured"))
        }
        Change::Fainted { pokemon } => (who(pokemon), "fainted".to_owned()),
        Change::Dragged { out, came_in } => (who(out), format!("dragged out for {}", who(came_in))),
        Change::Condition {
            on,
            effect,
            what,
            left,
            ..
        } => {
            let left = match (what, left) {
                (ConditionChange::Ended, _) => "ended".to_owned(),
                (ConditionChange::Changed, _) => "changed".to_owned(),
                (_, Some(1)) => "1 turn left".to_owned(),
                (_, Some(turns)) => format!("{turns} turns left"),
                (_, None) => "until it's ended".to_owned(),
            };
            // Baton Pass's copy says so, as the one it came from ends without a change, and
            // a condition started again says its state changed.
            let passed = match what {
                ConditionChange::Copied => "passed on, ",
                ConditionChange::Restarted => "started again, ",
                _ => "",
            };
            (
                holder_name(on).unwrap_or_else(|| "field".to_owned()),
                format!("{}: {passed}{left}", effect.name()),
            )
        }
        Change::MarkedFainted { pokemon, marked } => {
            let what = if *marked {
                "marked fainted"
            } else {
                "no longer marked fainted"
            };
            (who(pokemon), what.to_owned())
        }
        Change::Switched { out, came_in } => {
            (who(out), format!("switched out for {}", who(came_in)))
        }
        Change::LeftField { pokemon } => (who(pokemon), "left the field".to_owned()),
        Change::OffFieldInSlot { pokemon } => {
            (who(pokemon), "stayed in its slot, off the field".to_owned())
        }
        Change::Lineup { side, lineup } => {
            let places: Vec<String> = lineup.iter().map(ToString::to_string).collect();
            (side.to_string(), format!("lineup {}", places.join(" ")))
        }
        Change::Forme {
            pokemon, species, ..
        } => (who(pokemon), format!("forme → {species}")),
        Change::Transformed { pokemon, moves } => {
            let moves: Vec<String> = moves
                .iter()
                .map(|slot| format!("{} {}/{}", slot.id, slot.pp, slot.max_pp))
                .collect();
            (
                who(pokemon),
                format!("transformed, moves {}", moves.join(", ")),
            )
        }
        Change::Types { pokemon, to, .. } => {
            let types = to.set.as_ref().map_or_else(
                || "types of its forme".to_owned(),
                |set| {
                    let names: Vec<String> = set.iter().map(ToString::to_string).collect();
                    format!("types {}", names.join("/"))
                },
            );
            let added = to
                .added
                .map(|added| format!(", {added:?} added"))
                .unwrap_or_default();
            let hidden = if to.unknown { ", unknown to foes" } else { "" };
            (who(pokemon), format!("{types}{added}{hidden}"))
        }
        Change::CanMega { pokemon, to } => (
            who(pokemon),
            match to {
                Some(forme) => format!("can Mega Evolve into {forme}"),
                None => "can't Mega Evolve".to_owned(),
            },
        ),
        Change::ItemLost { pokemon, item } => (who(pokemon), format!("lost {item}")),
        Change::ItemSet { pokemon, from, to } => {
            let name =
                |item: &Option<ItemId>| item.map_or_else(|| "nothing".into(), |i| i.to_string());
            (who(pokemon), format!("item {} → {}", name(from), name(to)))
        }
        Change::ItemHistory { pokemon, from, to } => {
            (who(pokemon), format!("item history {from:?} → {to:?}"))
        }
        Change::PerBattleAbilityState { pokemon, from, to } => {
            (who(pokemon), per_battle_ability_words(*from, *to))
        }
        Change::Disabled {
            pokemon,
            id,
            disabled,
            hidden,
        } => {
            let what = match (disabled, hidden) {
                (false, _) => "not disabled",
                (true, false) => "disabled",
                (true, true) => "disabled out of sight",
            };
            (who(pokemon), format!("{id} {what}"))
        }
        Change::Trapped { pokemon, from, to } => {
            (who(pokemon), format!("trapped {from:?} → {to:?}"))
        }
        Change::Unseen { pokemon, to, .. } => (who(pokemon), format!("unseen {to:?}")),
        Change::Revealed { side, revealed } => (side.to_string(), format!("revealed {revealed:?}")),
        Change::CurrentAbilityState { pokemon, from, to } => {
            (who(pokemon), format!("ability state {from:?} → {to:?}"))
        }
        Change::ItemState { pokemon, from, to } => {
            (who(pokemon), format!("item state {from:?} → {to:?}"))
        }
        Change::StartOrder {
            pokemon,
            of,
            from,
            to,
        } => (
            who(pokemon),
            format!("{of:?} start order {from:?} → {to:?}"),
        ),
        Change::Numbered { order } => ("field".to_owned(), format!("handed out order {order:?}")),
        Change::RecordedSpeed { pokemon, from, to } => {
            (who(pokemon), format!("recorded Speed {from} → {to}"))
        }
        Change::StoredStats { pokemon, from, to } => (
            who(pokemon),
            format!(
                "stats in battle {} → {}",
                stats_words(from),
                stats_words(to)
            ),
        ),
        Change::LastMove { pokemon, from, to } => (
            who(pokemon),
            format!("last move {} → {}", move_or_none(*from), move_or_none(*to)),
        ),
        Change::LastMoveUsed { pokemon, to, .. } => (
            who(pokemon),
            format!(
                "last move set out to use → {}",
                to.map_or_else(|| "none".to_owned(), |used| used.id.to_string())
            ),
        ),
        Change::LastMoveTarget { pokemon, from, to } => (
            who(pokemon),
            format!("last move aimed at {from:?} → {to:?}"),
        ),
        Change::BattleLastMove { from, to } => (
            "field".to_owned(),
            format!(
                "last move in the battle {} → {}",
                move_or_none(*from),
                move_or_none(*to)
            ),
        ),
        Change::TurnHistory { pokemon, from, to } => {
            (who(pokemon), format!("turn history {from:?} → {to:?}"))
        }
        Change::TimesAttacked { pokemon, from, to } => {
            (who(pokemon), format!("times attacked {from} → {to}"))
        }
        Change::ActiveTurns { pokemon, from, to } => {
            (who(pokemon), format!("active turns {from} → {to}"))
        }
        Change::ActiveMoveActions { pokemon, from, to } => {
            (who(pokemon), format!("move actions {from} → {to}"))
        }
        Change::MoveUsed { pokemon, id, used } => (who(pokemon), format!("{id} used {used}")),
        Change::AttackedBy { pokemon, attackers } => {
            (who(pokemon), format!("attacked by {attackers:?}"))
        }
        // A kind added to the engine since; the tests say which.
        _ => return None,
    })
}

/// Stats other than HP, in a few words: `atk 120, def 95, spa 80, spd 95, spe 100`.
fn stats_words(stats: &StatsTable) -> String {
    format!(
        "atk {}, def {}, spa {}, spd {}, spe {}",
        stats.atk, stats.def, stats.spa, stats.spd, stats.spe
    )
}

/// The marks a change to what a Pokémon's abilities keep for the whole battle sets:
/// `Supersweet Syrup used`. Each is set once and never cleared, so a change names the
/// ones it sets, in the words the viewer gave each before they shared one change. One
/// that sets none, which the engine never writes, is given as it is.
fn per_battle_ability_words(from: PerBattleAbilityState, to: PerBattleAbilityState) -> String {
    let marks = [
        (
            from.supersweet_syrup_used,
            to.supersweet_syrup_used,
            "Supersweet Syrup used",
        ),
        (
            from.battle_bond_used,
            to.battle_bond_used,
            "Battle Bond used",
        ),
        (
            from.zero_to_hero_shown,
            to.zero_to_hero_shown,
            "Zero to Hero message shown",
        ),
    ];
    let set: Vec<&str> = marks
        .iter()
        .filter(|(before, after, _)| !before && *after)
        .map(|(_, _, words)| *words)
        .collect();
    if set.is_empty() {
        format!("per-battle ability state {from:?} → {to:?}")
    } else {
        set.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_change_is_worded() {
        let unworded: Vec<Change> = ps_engine::variant_examples::changes()
            .into_iter()
            .filter(|change| known_change_words(change).is_none())
            .collect();
        assert!(unworded.is_empty(), "no words for {unworded:?}");
    }

    #[test]
    fn per_battle_ability_marks_keep_their_words() {
        let before = PerBattleAbilityState::default();
        let mut syrup = before;
        syrup.supersweet_syrup_used = true;
        assert_eq!(
            per_battle_ability_words(before, syrup),
            "Supersweet Syrup used"
        );
        let mut both = syrup;
        both.zero_to_hero_shown = true;
        assert_eq!(
            per_battle_ability_words(syrup, both),
            "Zero to Hero message shown"
        );
        let mut bond = before;
        bond.battle_bond_used = true;
        assert_eq!(per_battle_ability_words(before, bond), "Battle Bond used");
    }
}
