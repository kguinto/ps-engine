//! Lightning Rod and Storm Drain drawing a move aimed at one Pokémon to their holder, in
//! doubles, as Showdown's `RedirectTarget` event with their `onAnyRedirectTarget`.
//!
//! Showdown asks them in `getMoveTargets`, once `ModifyType` has changed the move's type
//! (`modify_type.rs`), as Liquid Voice makes a sound move Water, which Storm Drain then
//! draws. So `targets.rs` aims a move first and leaves the question open
//! ([`Undrawn`]), and [`draw`] answers it with the move's type once `ModifyType` has
//! run, before the `move` line (`use_move.rs`), which names the holder that drew it.
//! The holder says so after the `move` line.

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::effects;
use crate::moves;
use crate::smart_target;
use crate::targets::{Aim, land};
use crate::{AbilityId, GameType, MoveId, MoveTarget, PokemonId, Position, TypeName};

/// A move aimed at one Pokémon that an ability may still draw elsewhere.
#[derive(Clone, Copy)]
pub(crate) struct Undrawn {
    /// How the move is aimed.
    pub(crate) aimed: MoveTarget,
    /// The Pokémon it's aimed at.
    pub(crate) target: PokemonId,
    /// Whether that's a partner that has fainted, which the move fails against unless an
    /// ability draws it.
    pub(crate) fainted_partner: bool,
    /// Whether it's Dragon Darts, which hits the target and its partner unless an
    /// ability draws it (`smart_target.rs`).
    pub(crate) smart: bool,
}

impl Undrawn {
    /// Aimed this way at a Pokémon that hasn't fainted, or at a foe.
    pub(crate) const fn at(aimed: MoveTarget, target: PokemonId) -> Self {
        Self {
            aimed,
            target,
            fainted_partner: false,
            smart: false,
        }
    }
}

/// Lets Lightning Rod or Storm Drain draw a move aimed at one Pokémon, now that the
/// move's type, `move_type`, is known, as Showdown's `getMoveTargets` asks once
/// `ModifyType` has run. A move aimed at a partner that has fainted goes to the holder
/// that draws it, if one does, and otherwise stays aimed as it was. Dragon Darts that no
/// ability draws hits its target and the target's partner (`smart_target.rs`); one that
/// an ability draws, even to the Pokémon already aimed at, hits that one only.
pub(crate) fn draw(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    move_type: Option<TypeName>,
    aim: &mut Aim,
) {
    let Some(undrawn) = aim.undrawn.take() else {
        return;
    };
    let draws = drawer(battle, user, id, undrawn.aimed, move_type);
    // A holder that's already the target keeps it, without saying so.
    let drawn_by = draws.filter(|&(holder, _)| holder != undrawn.target);
    if undrawn.fainted_partner {
        if let Some((holder, ability)) = drawn_by {
            *aim = Aim::at(holder);
            aim.drawn_by = Some((holder, ability));
        }
        return;
    }
    if let Some((holder, _)) = draws {
        *aim = land(battle, Some(holder));
        aim.drawn_by = drawn_by;
    } else if undrawn.smart
        && let Some(&target) = aim.targets.first()
    {
        let (targets, still) = smart_target::targets(battle, user, target);
        aim.shown = targets.first().copied();
        aim.targets = targets;
        aim.smart = still;
    }
}

/// The Pokémon whose ability draws a move aimed at one Pokémon to itself, and the
/// ability, if one does, as Showdown's `RedirectTarget` event in doubles: Lightning Rod
/// and Storm Drain, for a move of their type that could have been aimed at their holder.
/// They're asked fastest first, then by when their abilities started, and the first
/// that can draws it, with no roll (Showdown's `compareRedirectOrder`). A move that
/// keeps its target whatever happens, or a Pledge move, isn't drawn.
///
/// `move_type` is the move's type once `ModifyType` has changed it, as Liquid Voice
/// does.
fn drawer(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
    move_type: Option<TypeName>,
) -> Option<(PokemonId, AbilityId)> {
    let data = battle.patch.moves[id.as_str()];
    if battle.state.game_type() != GameType::Doubles
        || data.tracks_target == Some(true)
        || data.flags.contains(&MoveFlag::Pledgecombo)
    {
        return None;
    }
    // Showdown treats a move aimed at a random foe, or at a foe, as aimed at anyone
    // next to its user.
    let as_if = match kind {
        MoveTarget::RandomNormal | MoveTarget::AdjacentFoe => MoveTarget::Normal,
        other => other,
    };
    let user_at = battle.state.position(user)?;
    let mut holders: Vec<(i32, u32, Position, PokemonId, AbilityId)> = Vec::new();
    for (at, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        let pokemon = battle.state.pokemon(holder);
        let ability = pokemon.ability();
        // Mold Breaker's move isn't drawn by an ability it ignores.
        let draws = effects::ability(ability)
            .filter(|_| !battle.ability_ignored(holder))
            .and_then(|hooks| hooks.redirect);
        if draws.is_some() && draws == move_type {
            let order = pokemon.ability_order().number();
            holders.push((-pokemon.recorded_speed(), order, at, holder, ability));
        }
    }
    holders.sort_by_key(|&(speed, order, ..)| (speed, order));
    let (_, _, _, holder, ability) = holders
        .into_iter()
        .find(|&(_, _, at, ..)| moves::valid_target(as_if, user_at, at))?;
    Some((holder, ability))
}
