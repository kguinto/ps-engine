//! What the engine knows about moves: who they can be aimed at, and which it can use.
//!
//! Most status moves have no code of their own in Showdown: what they do is all in their
//! data, such as Swords Dance's `boosts` or Recover's `heal`. The engine uses any of
//! those whose data asks only for what it has: raising and lowering stats, healing the
//! user, and paralysing, as Thunder Wave does, aimed at one Pokémon. A move with code
//! of its own (`effects_with_code.rs`) is used only if it's ported, in a file of its own
//! under `moves/`. Ported moves can also be aimed at the whole field or their own side,
//! as Trick Room and Tailwind are.
//! Attacks with no code are used if they hit one Pokémon once, with nothing more than
//! damage, draining and recoil. Anything else stops the battle with an error naming it
//! when it's used.

mod helpinghand;
mod spite;
mod tailwind;
mod trickroom;

use std::borrow::Cow;

use ps_data::{Move, MoveCategory, MoveFlag};

use crate::battle::Battle;
use crate::{
    BoostStat, Effect, MoveId, MoveTarget, Pokemon, PokemonId, Position, StatusId, StepError,
    TypeName,
};

/// What a ported move does beyond its data, each called with its user and target.
#[derive(Clone, Copy)]
pub(crate) struct MoveHooks {
    /// Whether it can hit, as Showdown's `onTryHit`. If not, the move fails.
    pub try_hit: Option<fn(&Battle<'_>, PokemonId, PokemonId) -> bool>,
    /// What it does on hitting, as Showdown's `onHit` or the condition it starts. It
    /// says whether it did anything.
    pub hit: fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<bool, StepError>,
}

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

/// What a ported move does beyond its data, or `None` if it has no code in Showdown.
fn hooks(id: MoveId) -> Option<MoveHooks> {
    Some(match id.as_str() {
        "helpinghand" => helpinghand::HOOKS,
        "spite" => spite::HOOKS,
        "tailwind" => tailwind::HOOKS,
        "trickroom" => trickroom::HOOKS,
        _ => return None,
    })
}

/// A move the engine can use: its data, and what it does beyond that.
pub(crate) struct Usable {
    pub id: MoveId,
    pub data: &'static Move,
    pub hooks: Option<MoveHooks>,
}

/// The move, if the engine can use it.
///
/// # Errors
///
/// If it can't, naming what it would need.
pub(crate) fn usable(battle: &Battle<'_>, id: MoveId) -> Result<Usable, StepError> {
    let data: &'static Move = battle.patch.moves[id.as_str()];
    let unported = || StepError::Unported(Cow::Owned(format!("move: {}", data.name)));
    let attack = data.category != MoveCategory::Status;
    let hooks = hooks(id);
    if hooks.is_none() && Effect::Move(id).has_code() {
        return Err(unported());
    }
    let aimed = matches!(
        data.target,
        MoveTarget::Self_
            | MoveTarget::Normal
            | MoveTarget::AdjacentFoe
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
    ) || (hooks.is_some()
        && matches!(data.target, MoveTarget::All | MoveTarget::AllySide));
    if attack && !aimed {
        return Err(StepError::Unported(Cow::Borrowed(
            "attacks that hit more than one Pokémon",
        )));
    }
    // Data the engine doesn't act on yet. A ported move's hooks do what its
    // `volatileStatus`, `sideCondition` or `pseudoWeather` asks.
    // Paralysis is the only status ported.
    let more = data
        .status
        .is_some_and(|status| attack || status != StatusId::Par)
        || (data.volatile_status.is_some() && hooks.is_none())
        || (data.side_condition.is_some() && hooks.is_none())
        || data.slot_condition.is_some()
        || (data.pseudo_weather.is_some() && hooks.is_none())
        || data.terrain.is_some()
        || data.weather.is_some()
        || data.secondary.is_some()
        || data.secondaries.is_some()
        || data.self_.is_some()
        || data.self_boost.is_some()
        // A status move that makes its user faint if it hits, such as Memento, is ported.
        || (data.selfdestruct.is_some()
            && (attack || data.selfdestruct != Some(ps_data::SelfDestruct::IfHit)))
        || data.self_switch.is_some()
        || data.force_switch.is_some()
        || data.stalling_move.is_some()
        || data.calls_move.is_some()
        || data.multihit.is_some()
        || data.ohko.is_some()
        || data.breaks_protect.is_some()
        || data.has_crash_damage.is_some()
        || data.mind_blown_recoil.is_some()
        || data.struggle_recoil.is_some()
        || data.sleep_usable.is_some()
        || data.thaws_target.is_some()
        // An attack's stat changes come from its side effects, which aren't ported.
        || (attack && (data.boosts.is_some() || data.heal.is_some()))
        // Damage that doesn't depend on stats is only for attacks.
        || (!attack && data.damage.is_some())
        // Powder moves don't affect Grass types, which isn't ported.
        || data.flags.contains(&MoveFlag::Powder);
    if !aimed || more {
        return Err(unported());
    }
    Ok(Usable { id, data, hooks })
}

/// A move's priority when this Pokémon uses it: Prankster raises a status move's by 1.
pub(crate) fn priority(state: &crate::BattleState, user: PokemonId, data: &Move) -> i8 {
    let prankster = state.pokemon(user).ability().as_str() == "prankster";
    data.priority + i8::from(prankster && data.category == MoveCategory::Status)
}

/// Who a move is aimed at when its user chooses it. Curse is a different move for
/// Ghost types, aimed at a foe, and in Champions at the user for anyone else.
pub(crate) fn target_type(
    battle_patch: &ps_data::Patch,
    pokemon: &Pokemon,
    id: MoveId,
) -> MoveTarget {
    if id.as_str() == "curse" && !pokemon.types().contains(&TypeName::Ghost) {
        return MoveTarget::Self_;
    }
    battle_patch.moves[id.as_str()].target
}

/// Whether a move aimed this way needs its target chosen in doubles, as Showdown's
/// `targetTypeChoices`.
pub(crate) const fn needs_target(target: MoveTarget) -> bool {
    matches!(
        target,
        MoveTarget::Normal
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
            | MoveTarget::AdjacentFoe
    )
}

/// Whether a user can aim a move this way at a position, as Showdown's `validTargetLoc`
/// in doubles, where every position is next to every other.
pub(crate) fn valid_target(kind: MoveTarget, user: Position, target: Position) -> bool {
    let is_self = user == target;
    let is_foe = user.side != target.side;
    match kind {
        MoveTarget::RandomNormal | MoveTarget::Scripted | MoveTarget::Normal | MoveTarget::Any => {
            !is_self
        }
        MoveTarget::AdjacentAlly => !is_self && !is_foe,
        MoveTarget::AdjacentAllyOrSelf => !is_foe,
        MoveTarget::AdjacentFoe => is_foe,
        _ => false,
    }
}

/// The stat changes in a move's data, in the order Showdown makes them.
pub(crate) fn boosts(data: &Move) -> Vec<(BoostStat, i8)> {
    let Some(table) = &data.boosts else {
        return Vec::new();
    };
    let stage = |stat| match stat {
        BoostStat::Atk => table.atk,
        BoostStat::Def => table.def,
        BoostStat::Spa => table.spa,
        BoostStat::Spd => table.spd,
        BoostStat::Spe => table.spe,
        BoostStat::Accuracy => table.accuracy,
        BoostStat::Evasion => table.evasion,
    };
    let id = ps_data::to_id(&data.name);
    let order = LISTED_ORDER
        .iter()
        .find(|(listed, _)| *listed == id.as_str())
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
