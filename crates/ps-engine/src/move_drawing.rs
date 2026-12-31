//! Effects drawing a move aimed at one Pokémon to their holder, in doubles, as Showdown's
//! `RedirectTarget` event: Follow Me's and Rage Powder's conditions, with their
//! `onFoeRedirectTarget` at priority 1 (`moves/followme.rs`), then Lightning Rod and Storm
//! Drain, with their `onAnyRedirectTarget` at priority 0.
//!
//! Showdown asks them in `getMoveTargets`, once `ModifyType` has changed the move's type
//! (`modify_type.rs`), as Liquid Voice makes a sound move Water, which Storm Drain then
//! draws. So `targets.rs` aims a move first and leaves the question open
//! ([`Undrawn`]), and [`draw`] answers it with the move's type once `ModifyType` has
//! run, before the `move` line (`use_move.rs`), which names the holder that drew it.
//! An ability's holder says so after the `move` line; Follow Me and Rage Powder say
//! nothing.
//!
//! A move that keeps its target, as Snipe Shot does, or that Stalwart makes keep it
//! (`effects/abilities/stalwart.rs`), isn't drawn. Nor, in the Showdown each patch
//! before 2026.9.9 is checked against, is a move about to charge, as Electro Shot on its
//! first turn (`charge_turn.rs`): it strikes where it was aimed, which `twoturnmove`
//! keeps either way, and is drawn only as it strikes.

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::charge_turn;
use crate::effects;
use crate::moves::{self, Usable, followme};
use crate::smart_target;
use crate::targets::{Aim, land};
use crate::{
    AbilityId, GameType, MoveId, MoveTarget, PatchId, PokemonId, Position, StepError, TypeName,
};

/// The first patch whose Showdown draws a move on the turn it charges.
const CHARGING_DRAWN_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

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

/// Lets an effect draw a move aimed at one Pokémon, now that the move's type is known,
/// as Showdown's `getMoveTargets` asks once `ModifyType` has run. A move aimed at a
/// partner that has fainted goes to the holder that draws it, if one does, and otherwise
/// stays aimed as it was. Dragon Darts that nothing draws hits its target and the
/// target's partner (`smart_target.rs`); one that something draws, even to the Pokémon
/// already aimed at, hits that one only.
///
/// # Errors
///
/// If Rage Powder can't ask whether the move's user is immune to powder.
pub(crate) fn draw(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &Usable,
    aim: &mut Aim,
) -> Result<(), StepError> {
    let Some(undrawn) = aim.undrawn.take() else {
        return Ok(());
    };
    let draws = drawer(battle, user, usable, undrawn.aimed)?;
    // A holder that's already the target keeps it, without saying so, as does the
    // holder of Follow Me or Rage Powder.
    let said = |&(holder, ability): &(PokemonId, Option<AbilityId>)| {
        ability
            .filter(|_| holder != undrawn.target)
            .map(|ability| (holder, ability))
    };
    let drawn_by = draws.as_ref().and_then(said);
    if undrawn.fainted_partner {
        if let Some((holder, _)) = draws.filter(|&(holder, _)| holder != undrawn.target) {
            *aim = Aim::at(holder);
            aim.drawn_by = drawn_by;
        }
        return Ok(());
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
    Ok(())
}

/// The Pokémon that draws a move aimed this way (`kind`) at one Pokémon to itself, as
/// Showdown's `RedirectTarget` event in doubles, with the ability that draws it if it's
/// an ability's: first Follow Me's or Rage Powder's holder ([`follower`]), then an
/// ability's ([`ability_drawer`]). A move that keeps its target isn't drawn, nor one
/// about to charge before [`CHARGING_DRAWN_FROM`].
fn drawer(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &Usable,
    kind: MoveTarget,
) -> Result<Option<(PokemonId, Option<AbilityId>)>, StepError> {
    if battle.state.game_type() != GameType::Doubles || usable.tracks_target {
        return Ok(None);
    }
    if battle.state.patch() < CHARGING_DRAWN_FROM
        && charge_turn::will_charge(battle, user, usable.id)
    {
        return Ok(None);
    }
    if let Some(holder) = follower(battle, user, kind)? {
        return Ok(Some((holder, None)));
    }
    let drawer = ability_drawer(battle, user, usable.id, kind, usable.kind);
    Ok(drawer.map(|(holder, ability)| (holder, Some(ability))))
}

/// The foe of `user` whose Follow Me or Rage Powder draws its move, aimed this way
/// (`kind`), if one does, in doubles. Their `onFoeRedirectTarget` handlers share a
/// priority, so they're asked fastest first, then by when their holders' abilities
/// started, with no roll (Showdown's `compareRedirectOrder`), and the first that can
/// draws it.
///
/// # Errors
///
/// If Rage Powder can't ask whether `user` is immune to powder.
pub(crate) fn follower(
    battle: &mut Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
) -> Result<Option<PokemonId>, StepError> {
    if battle.state.game_type() != GameType::Doubles {
        return Ok(None);
    }
    let mut holders: Vec<(i32, u32, PokemonId)> = battle
        .foes(user)
        .into_iter()
        .filter(|&foe| {
            let volatiles = battle.state.pokemon(foe).volatiles();
            volatiles.get::<followme::FollowMe>().is_some()
                || volatiles.get::<followme::RagePowder>().is_some()
        })
        .map(|foe| {
            let pokemon = battle.state.pokemon(foe);
            (
                -pokemon.recorded_speed(),
                pokemon.ability_order().number(),
                foe,
            )
        })
        .collect();
    holders.sort_by_key(|&(speed, order, _)| (speed, order));
    for (_, _, holder) in holders {
        if followme::draws(battle, holder, user, kind)? {
            return Ok(Some(holder));
        }
    }
    Ok(None)
}

/// The Pokémon whose ability draws a move aimed at one Pokémon to itself, and the
/// ability, if one does: Lightning Rod and Storm Drain, for a move of their type that
/// could have been aimed at their holder. They're asked fastest first, then by when
/// their abilities started, and the first that can draws it, with no roll (Showdown's
/// `compareRedirectOrder`). A Pledge move isn't drawn.
///
/// `move_type` is the move's type once `ModifyType` has changed it, as Liquid Voice
/// does.
fn ability_drawer(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
    move_type: Option<TypeName>,
) -> Option<(PokemonId, AbilityId)> {
    let data = battle.patch.moves[id.as_str()];
    if data.flags.contains(&MoveFlag::Pledgecombo) {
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
