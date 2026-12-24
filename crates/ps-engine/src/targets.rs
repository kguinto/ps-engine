//! Who a move is aimed at, and who it hits: Showdown's `getTarget`, `getRandomTarget` and
//! `getMoveTargets` in Champions.
//!
//! A move aimed at one Pokémon hits the one chosen, or its user. A spread move hits
//! everyone next to its user that it can, its user's partner first for moves that hit
//! allies too, then the foes from the left. Showdown still picks one foe at random for
//! the `move` line to name, which is the roll `t1:p1a:rockslide:shown-target`; it
//! changes nothing else. With no foe left, the line names the foe on the left, and then,
//! if the move hits anyone, the last it hits instead.
//!
//! When a chosen foe has fainted, Showdown picks another foe at random, the roll
//! `t1:p1b:bodyslam:target`. With none left, the move is aimed at the foe on the left and
//! fails for want of a target. A move aimed at a partner that has fainted isn't aimed
//! again: it fails too, unless it could have been aimed at its user, which it then is.
//! A failing move's `move` line still names whom it was aimed at, as Showdown's does.
//!
//! A move aimed at the foes' side, such as Stealth Rock, names a foe picked as for a
//! spread move, the roll `t1:p2a:stealthrock:shown-target`, and sets its condition on
//! that foe's side. Showdown picks one when the move is chosen and again when it's
//! used; only the last counts.
//!
//! In singles a spread move names the foe without a roll, and a move aimed at one
//! Pokémon can be chosen without a target. Showdown's `getRandomTarget` then aims it at
//! the user if it can be, at nobody if it's aimed only at an ally, and otherwise at the
//! foe.
//!
//! In doubles, Lightning Rod and Storm Drain draw a move of their type aimed at one
//! Pokémon to their holder, if it could have been aimed there, saying so after the
//! `move` line, which names their holder (`drawn`).
//!
//! A move aimed its own way (`scripted`), as Counter and Comeuppance are, is chosen with
//! no target. In doubles Showdown aims it at a foe at random, the roll
//! `t1:p1a:counter:target`, and then the move's code may aim it elsewhere: at whoever
//! last hurt its user (`moves/counter.rs`, `moves/comeuppance.rs`).
//!
//! Dragon Darts is aimed in a way of its own, at its target and the target's partner
//! (`smart_target.rs`).
//!
//! Champions' `commanding` volatile also steers targets in Showdown, but nothing ported
//! starts it.

use std::borrow::Cow;

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::effects;
use crate::moves;
use crate::smart_target;
use crate::{
    AbilityId, EffectMoment, GameType, Moment, MoveId, MoveTarget, Pick, PokemonId, Position,
    Question, RollId, RollValue, Slot, StepError,
};

/// Who a move is aimed at.
pub(crate) struct Aim {
    /// Whom the `move` line names, or `None` for nobody, which Showdown writes `null`.
    pub shown: Option<PokemonId>,
    /// Whom it tries to hit, in order. With nobody, the move fails.
    pub targets: Vec<PokemonId>,
    /// The Pokémon whose ability drew the move to it from the target it was aimed at, as
    /// Lightning Rod does, which says so once the `move` line is written.
    pub drawn_by: Option<(PokemonId, AbilityId)>,
    /// Whether it hits each of its targets once, as Dragon Darts can
    /// (`smart_target.rs`).
    pub smart: bool,
}

impl Aim {
    /// Aimed at one Pokémon, which it tries to hit.
    fn at(target: PokemonId) -> Self {
        Self {
            shown: Some(target),
            targets: vec![target],
            drawn_by: None,
            smart: false,
        }
    }

    /// Named on the `move` line, if anyone, but with nobody to hit.
    const fn nobody(shown: Option<PokemonId>) -> Self {
        Self {
            shown,
            targets: Vec::new(),
            drawn_by: None,
            smart: false,
        }
    }
}

/// Whether a move aimed this way is aimed at the whole field or a side, rather than at
/// Pokémon. Showdown's `tryMoveHit` hits it without the steps that check each target
/// (`hit_steps.rs`), and no substitute stops it.
pub(crate) const fn at_field_or_side(kind: MoveTarget) -> bool {
    matches!(
        kind,
        MoveTarget::All | MoveTarget::AllySide | MoveTarget::FoeSide | MoveTarget::AllyTeam
    )
}

/// Whether a move is aimed only once its user is sure to use it, after the checks that
/// can stop it: one aimed its own way (`scripted`), in doubles. Showdown picks its foe
/// when it's chosen, and the harness names that pick only if the move is used.
pub(crate) fn aimed_late(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    battle.state.game_type() == GameType::Doubles
        && moves::target_type(battle.patch, battle.state.pokemon(user), id) == MoveTarget::Scripted
}

/// Whether a move aimed this way hits everyone next to its user.
pub(crate) const fn spread(kind: MoveTarget) -> bool {
    matches!(kind, MoveTarget::AllAdjacent | MoveTarget::AllAdjacentFoes)
}

/// Who a move is aimed at. `occurrence` is which use of the move this will be this
/// turn, for the names of its rolls.
///
/// # Errors
///
/// If a roll can't be made, or the move is chosen without a target in doubles.
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    occurrence: u8,
) -> Result<Aim, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let kind = moves::target_type(battle.patch, battle.state.pokemon(user), id);
    // Moves aimed at the user, its side or the whole field show the user as their target.
    if matches!(
        kind,
        MoveTarget::Self_ | MoveTarget::AllySide | MoveTarget::All
    ) {
        return Ok(Aim::at(user));
    }
    let roll = |battle: &Battle<'_>, question| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: crate::Effect::Move(id).name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question,
    };
    // Showdown aims a move at the foes' side at a foe picked as for a spread move, which
    // the `move` line names, and sets it on that foe's side.
    if kind == MoveTarget::FoeSide {
        let foe = shown_foe(battle, user, roll(battle, Question::ShownTarget))?;
        return Ok(Aim::at(foe));
    }
    if spread(kind) {
        let foes = battle.foes(user);
        let shown = shown_foe(battle, user, roll(battle, Question::ShownTarget))?;
        let mut targets: Vec<PokemonId> = Vec::new();
        if kind == MoveTarget::AllAdjacent {
            targets.extend(
                battle
                    .state
                    .active()
                    .into_iter()
                    .map(|(_, id)| id)
                    .filter(|&id| {
                        id.side == user.side && id != user && battle.state.pokemon(id).hp() > 0
                    }),
            );
        }
        targets.extend(foes);
        // Showdown names the last it hits instead of a foe it can't.
        let shown = match targets.last() {
            Some(&last) if !targets.contains(&shown) => last,
            _ => shown,
        };
        return Ok(Aim {
            shown: Some(shown),
            targets,
            drawn_by: None,
            smart: false,
        });
    }
    let name = roll(battle, Question::Target);
    if kind == MoveTarget::Scripted {
        return scripted(battle, user, id, name);
    }
    let smart = smart_target::is(battle.patch.moves[id.as_str()]);
    // Showdown's `getTarget` aims a move aimed at random, as Struggle is, at random
    // whatever was chosen.
    let target = if kind == MoveTarget::RandomNormal {
        random_target(battle, user, kind, name)?
    } else if smart {
        smart_aimed(battle, user, kind, chosen, name)?
    } else {
        match aimed(battle, user, id, kind, position, chosen, name)? {
            Ok(target) => target,
            Err(aim) => return Ok(aim),
        }
    };
    let draws = target.and_then(|_| drawer(battle, user, id, kind));
    // A holder that's already the target keeps it, without saying so.
    let drawn_by = draws.filter(|&(holder, _)| Some(holder) != target);
    let target = draws.map_or(target, |(holder, _)| Some(holder));
    let mut aim = land(battle, target);
    aim.drawn_by = drawn_by;
    // An ability drawing Dragon Darts, even to the Pokémon already aimed at, makes it hit
    // that one only.
    if smart
        && draws.is_none()
        && let Some(&target) = aim.targets.first()
    {
        let (targets, still) = smart_target::targets(battle, user, target);
        aim.shown = targets.first().copied();
        aim.targets = targets;
        aim.smart = still;
    }
    Ok(aim)
}

/// Who a move aimed its own way (`scripted`), as Counter and Comeuppance are, is aimed
/// at. It's chosen with no target, so Showdown aims it at a foe picked at random by the
/// roll `name`, in doubles, or at the foe, in singles; then where the move's own code
/// says, as Comeuppance's `onModifyTarget` does; at a foe picked at random again if a
/// foe it's aimed at has fainted; then, in doubles, where its user's condition says, as
/// Counter's `onRedirectTarget` does, or to an ability's holder that draws it.
///
/// Showdown picks the first foe when the move is chosen, and again if that foe has
/// fainted. The engine picks once, when the move is used, from the foes left then, which
/// gives the same result under the same name.
fn scripted(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    name: RollId,
) -> Result<Aim, StepError> {
    let kind = MoveTarget::Scripted;
    let mut target = random_target(battle, user, kind, name)?;
    if let Some(at) = moves::comeuppance::modify_target(battle, user, id) {
        target = battle.state.at(at);
    }
    if target.is_none_or(|target| target.side != user.side && battle.fainted(target)) {
        target = random_target(battle, user, kind, name)?;
    }
    if battle.state.game_type() == GameType::Doubles
        && let Some(at) = moves::counter::redirect(battle, user, id)
    {
        target = battle.state.at(at);
    }
    let drawn_by = target.and_then(|target| drawn(battle, user, id, kind, target));
    let target = drawn_by.map_or(target, |(holder, _)| Some(holder));
    let mut aim = land(battle, target);
    aim.drawn_by = drawn_by;
    Ok(aim)
}

/// Whom a move such as Dragon Darts is aimed at, as Showdown's `getTarget` for it: the
/// Pokémon chosen, unless it has fainted, even a partner; otherwise a foe at random.
fn smart_aimed(
    battle: &mut Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
    chosen: Option<Position>,
    name: RollId,
) -> Result<Option<PokemonId>, StepError> {
    match chosen.and_then(|at| battle.state.at(at)) {
        Some(target) if !battle.fainted(target) => Ok(Some(target)),
        // In doubles, Showdown aims a move without a target at random when it's chosen,
        // before the turn's order is known.
        _ if chosen.is_none() && battle.state.game_type() == GameType::Doubles => {
            Err(StepError::Unported(Cow::Borrowed("a move aimed at random")))
        }
        _ => random_target(battle, user, kind, name),
    }
}

/// The foe a spread move's `move` line names: one that hasn't fainted, picked at random
/// by the roll `name`, or the foe on the left if none is left. In singles, Showdown
/// names the foe without a roll.
fn shown_foe(
    battle: &mut Battle<'_>,
    user: PokemonId,
    name: RollId,
) -> Result<PokemonId, StepError> {
    let picked = if battle.state.game_type() == GameType::Singles {
        None
    } else {
        let foes = battle.foes(user);
        pick(battle, name, &foes)?
    };
    match picked {
        Some(foe) => Ok(foe),
        None => on_the_left(battle, user),
    }
}

/// Whom a move aimed at one chosen Pokémon is aimed at: `Ok` with the target, before any
/// ability draws it, or `Err` with the whole aim when that's settled already.
fn aimed(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
    position: Position,
    chosen: Option<Position>,
    name: RollId,
) -> Result<Result<Option<PokemonId>, Aim>, StepError> {
    let aimed = match chosen {
        Some(at) if moves::valid_target(kind, position, at) => battle.state.at(at),
        Some(_) => None,
        // In doubles, Showdown aims a move without a target at random when it's chosen,
        // before the turn's order is known.
        None if battle.state.game_type() == GameType::Doubles => {
            return Err(StepError::Unported(Cow::Borrowed("a move aimed at random")));
        }
        None => {
            return random_target(battle, user, kind, name).map(|target| Err(land(battle, target)));
        }
    };
    Ok(match aimed {
        Some(target) if !battle.fainted(target) => Ok(Some(target)),
        // A partner that has fainted stays the target, so the move fails, unless
        // Lightning Rod or Storm Drain draws it.
        Some(target) if target.side == user.side => {
            if let Some((holder, ability)) = drawn(battle, user, id, kind, target) {
                let mut aim = Aim::at(holder);
                aim.drawn_by = Some((holder, ability));
                return Ok(Err(aim));
            }
            Err(if kind == MoveTarget::AdjacentAllyOrSelf {
                Aim::at(user)
            } else {
                Aim::nobody(Some(target))
            })
        }
        _ => Ok(random_target(battle, user, kind, name)?),
    })
}

/// The Pokémon whose ability draws a move aimed at one Pokémon to itself, and the
/// ability, if one does, as Showdown's `RedirectTarget` event in doubles: Lightning Rod
/// and Storm Drain, for a move of their type that could have been aimed at their holder.
/// They're asked fastest first, then by when their abilities started, and the first
/// that can draws it, with no roll (Showdown's `compareRedirectOrder`). A move that
/// keeps its target whatever happens, or a Pledge move, isn't drawn.
///
/// It reads the move's type from its data. Electrify, Liquid Voice and Weather Ball
/// change a move's type first (Showdown's `ModifyType` event), so once they're ported
/// this needs the changed type, as `absorb` in `effects/abilities.rs` has.
fn drawer(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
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
        if draws == Some(data.r#type) {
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

/// The Pokémon whose ability draws a move to itself from `target`, and the ability, as
/// [`drawer`], unless it's `target` itself, which keeps the move without saying so.
fn drawn(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
    target: PokemonId,
) -> Option<(PokemonId, AbilityId)> {
    drawer(battle, user, id, kind).filter(|&(holder, _)| holder != target)
}

/// Who a move aimed at one Pokémon hits: nobody if it's aimed at nobody, or at a
/// Pokémon that has fainted, as Showdown's `getMoveTargets`.
fn land(battle: &Battle<'_>, target: Option<PokemonId>) -> Aim {
    match target {
        Some(target) if !battle.fainted(target) => Aim::at(target),
        shown => Aim::nobody(shown),
    }
}

/// Whom Showdown's `getRandomTarget` aims a move at when its chosen target can't be:
/// its user, if the move can be aimed at it; a partner, at random, if it's aimed only at
/// one; otherwise a foe that hasn't fainted, at random, or the foe on the left if none
/// is left.
fn random_target(
    battle: &mut Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
    name: RollId,
) -> Result<Option<PokemonId>, StepError> {
    let singles = battle.state.game_type() == GameType::Singles;
    match kind {
        MoveTarget::Self_
        | MoveTarget::All
        | MoveTarget::AllySide
        | MoveTarget::AllyTeam
        | MoveTarget::AdjacentAllyOrSelf => Ok(Some(user)),
        MoveTarget::AdjacentAlly if singles => Ok(None),
        MoveTarget::AdjacentAlly => {
            let partners: Vec<PokemonId> = battle
                .state
                .active()
                .into_iter()
                .map(|(_, id)| id)
                .filter(|&id| {
                    id.side == user.side && id != user && battle.state.pokemon(id).hp() > 0
                })
                .collect();
            pick(battle, name, &partners)
        }
        _ if singles => on_the_left(battle, user).map(Some),
        _ => {
            let foes = battle.foes(user);
            match pick(battle, name, &foes)? {
                Some(foe) => Ok(Some(foe)),
                None => on_the_left(battle, user).map(Some),
            }
        }
    }
}

/// One of some Pokémon on the field, at random as Showdown's `sample`, or `None` if
/// there are none, which takes no roll.
fn pick(
    battle: &mut Battle<'_>,
    name: RollId,
    among: &[PokemonId],
) -> Result<Option<PokemonId>, StepError> {
    let Some(&first) = among.first() else {
        return Ok(None);
    };
    let at = |id: PokemonId| battle.state.position(id).expect("it's on the field");
    let list: Vec<RollValue> = among
        .iter()
        .map(|&id| RollValue::Pick(Pick::Position(at(id))))
        .collect();
    Ok(Some(match battle.dice.sample(name, &list)? {
        RollValue::Pick(Pick::Position(at)) => battle.state.at(at).unwrap_or(first),
        _ => first,
    }))
}

/// The foe on the left, fainted or not, as Showdown's `foe.active[0]`.
///
/// # Errors
///
/// If there's nobody there, which Showdown never has once a battle has started.
fn on_the_left(battle: &Battle<'_>, user: PokemonId) -> Result<PokemonId, StepError> {
    battle
        .state
        .at(Position::new(user.side.foe(), Slot::A))
        .ok_or(StepError::Unported(Cow::Borrowed(
            "a move aimed at an empty position",
        )))
}
