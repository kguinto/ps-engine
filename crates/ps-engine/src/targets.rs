//! Who a move is aimed at, and who it hits: Showdown's `getTarget`, `getRandomTarget` and
//! `getMoveTargets` in Champions.
//!
//! A move aimed at one Pokémon hits the one chosen, or its user. A spread move hits
//! everyone next to its user that it can, with a foe picked at random for the `move`
//! line to name (`spread_target.rs`), as does a move its own `onModifyMove` makes a
//! spread move, as Expanding Force's does on Psychic Terrain.
//!
//! When a chosen foe has fainted, Showdown picks another foe at random, the roll
//! `t1:p1b:bodyslam:target`. With none left, the move is aimed at the foe on the left and
//! fails for want of a target. A move aimed at a partner that has fainted isn't aimed
//! again: it fails too, unless it could have been aimed at its user, which it then is.
//! A failing move's `move` line still names whom it was aimed at, as Showdown's does.
//!
//! A move that lands in a later turn, as Future Sight does, is the exception: Showdown's
//! `getMoveTargets` keeps a target that has fainted for it, as the attack is aimed at the
//! slot rather than at whoever is in it now. So it's aimed at a fainted partner, or at
//! the fainted foe on the left, as any move would be, and goes on to mark that slot.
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
//! In doubles only the automatic choice leaves a move aimed at one Pokémon without a
//! target. Showdown aims it as the choice is made, with `getRandomTarget`: at the user if
//! it can be, and otherwise at a foe that hasn't fainted, at random. The engine makes
//! that pick as the move is used, the roll `t1:p1a:bodyslam:target`, among the foes left
//! then. That gives Showdown's result, as Showdown picks again if the foe it picked has
//! fainted, and the harness names Showdown's last pick. A move aimed at a partner is
//! aimed at it as the choice is made (`turn_choice.rs`).
//!
//! In doubles, a foe's Follow Me or Rage Powder draws a move aimed at one Pokémon to its
//! user, and Lightning Rod and Storm Drain draw a move of their type to their holder,
//! saying so after the `move` line, if it could have been aimed there. The `move` line
//! names the Pokémon it's drawn to. Showdown asks them in `getMoveTargets`, once
//! `ModifyType` has changed the move's type (`modify_type.rs`), so a move is aimed first
//! with the question left open ([`Aim::undrawn`]), and `move_drawing.rs` answers it once
//! the type is known, before the `move` line.
//!
//! A move aimed at its user and its partners (`allies`), as Howl is, hits each of them
//! with HP left, and is a spread move when that's more than one.
//!
//! A move is aimed at a position, so once Ally Switch has swapped two partners, it goes to
//! whoever is there, unless it keeps its target (`swap_position.rs`). One left aimed at
//! its user's own position fails, as Showdown's `getTarget` aims it at nobody, unless it
//! lands in a later turn, which is then aimed at its user.
//!
//! A move aimed its own way (`scripted`), as Counter and Comeuppance are, is aimed as
//! `scripted_target.rs` says.
//!
//! Dragon Darts is aimed in a way of its own, at its target and the target's partner
//! (`smart_target.rs`).
//!
//! Champions' `commanding` volatile also steers targets in Showdown, but nothing ported
//! starts it.

use std::borrow::Cow;

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::move_drawing::Undrawn;
use crate::moves;
use crate::scripted_target;
use crate::smart_target;
use crate::spread_target;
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
    /// The aim before Lightning Rod or Storm Drain may draw the move, which waits for
    /// its type (`move_drawing.rs`).
    pub undrawn: Option<Undrawn>,
}

impl Aim {
    /// Aimed at one Pokémon, which it tries to hit.
    pub(crate) fn at(target: PokemonId) -> Self {
        Self {
            shown: Some(target),
            targets: vec![target],
            drawn_by: None,
            smart: false,
            undrawn: None,
        }
    }

    /// Named on the `move` line, if anyone, but with nobody to hit.
    const fn nobody(shown: Option<PokemonId>) -> Self {
        Self {
            shown,
            targets: Vec::new(),
            drawn_by: None,
            smart: false,
            undrawn: None,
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

/// Whether a move aimed this way hits everyone next to its user.
pub(crate) const fn spread(kind: MoveTarget) -> bool {
    matches!(kind, MoveTarget::AllAdjacent | MoveTarget::AllAdjacentFoes)
}

/// Who a move is aimed at. `occurrence` is which use of the move this will be this
/// turn, for the names of its rolls.
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    occurrence: u8,
) -> Result<Aim, StepError> {
    aim_as(battle, user, id, chosen, occurrence, false)
}

/// Who a move used from inside another is aimed at (`called_move.rs`): as a move chosen
/// with no target, but Showdown's `useMove` has no target picked when the choice was
/// made, so a move aimed its own way is aimed at random only if its own code doesn't aim
/// it (`scripted_target.rs`).
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn aim_called(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    occurrence: u8,
) -> Result<Aim, StepError> {
    aim_as(battle, user, id, None, occurrence, true)
}

/// Who a move is aimed at, `called` from inside another or not.
fn aim_as(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    occurrence: u8,
    called: bool,
) -> Result<Aim, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let kind = moves::curse::aimed_kind(battle, user, id, position, chosen)
        .unwrap_or_else(|| moves::target_type(battle.patch, battle.state.pokemon(user), id));
    // Moves aimed at the user, its side or the whole field show the user as their target.
    if matches!(
        kind,
        MoveTarget::Self_ | MoveTarget::AllySide | MoveTarget::All
    ) {
        return Ok(Aim::at(user));
    }
    if kind == MoveTarget::Allies {
        return Ok(allies(battle, user));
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
        let foe = spread_target::shown_foe(battle, user, roll(battle, Question::ShownTarget))?;
        return Ok(Aim::at(foe));
    }
    if spread(kind) {
        return spread_target::spread_aim(battle, user, kind, roll(battle, Question::ShownTarget));
    }
    let name = roll(battle, Question::Target);
    if kind == MoveTarget::Scripted {
        return scripted_target::aim(battle, user, id, name, !called);
    }
    let smart = smart_target::is(battle.patch.moves[id.as_str()]);
    // Showdown's `getTarget` aims a move aimed at random, as Struggle is, at random
    // whatever was chosen.
    let target = if kind == MoveTarget::RandomNormal {
        random_target(battle, user, kind, name)?
    } else if smart {
        smart_target::aimed_at(battle, user, kind, chosen, name)?
    } else {
        match aimed(battle, user, id, kind, position, chosen, name)? {
            Ok(target) => target,
            Err(aim) => return Ok(aim),
        }
    };
    let mut aim = land_aimed(battle, id, target);
    aim.undrawn = target.map(|target| Undrawn {
        aimed: kind,
        target,
        fainted_partner: false,
        smart,
    });
    Ok(aim)
}

/// Whom a move aimed at its user and its partners, as Howl is, hits: each of them on the
/// field with HP left, from the left, as Showdown's `alliesAndSelf`. The `move` line
/// names the user.
fn allies(battle: &Battle<'_>, user: PokemonId) -> Aim {
    let targets = battle
        .state
        .active()
        .into_iter()
        .map(|(_, id)| id)
        .filter(|&id| id.side == user.side && battle.state.pokemon(id).hp() > 0)
        .collect();
    Aim {
        shown: Some(user),
        targets,
        drawn_by: None,
        smart: false,
        undrawn: None,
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
        // A swap, as Ally Switch makes, can leave a move aimed at its user's own place.
        Some(at) if at == position && aimed_at_self_fails(battle, user, kind) => {
            let future = battle.patch.moves[id.as_str()]
                .flags
                .contains(&MoveFlag::Futuremove);
            return Ok(Err(if future {
                Aim::at(user)
            } else {
                Aim::nobody(None)
            }));
        }
        Some(at) if moves::valid_target(kind, position, at) => battle.state.at(at),
        Some(_) => None,
        // In doubles, only the automatic choice leaves a move without a target. Showdown
        // aims it at random as the choice is made, and again here if that one has
        // fainted: picking once, here, gives the same result (`turn_choice.rs`).
        None if battle.state.game_type() == GameType::Doubles => None,
        None => {
            return random_target(battle, user, kind, name)
                .map(|target| Err(land_aimed(battle, id, target)));
        }
    };
    Ok(match aimed {
        Some(target) if !battle.fainted(target) => Ok(Some(target)),
        // A partner that has fainted stays the target, so the move fails, unless
        // Lightning Rod or Storm Drain draws it (`move_drawing.rs`), or it lands in a
        // later turn, on the partner's slot.
        Some(target) if target.side == user.side => {
            let mut aim = if kind == MoveTarget::AdjacentAllyOrSelf {
                Aim::at(user)
            } else {
                land_aimed(battle, id, Some(target))
            };
            aim.undrawn = Some(Undrawn {
                aimed: kind,
                target,
                fainted_partner: true,
                smart: false,
            });
            Err(aim)
        }
        _ => Ok(random_target(battle, user, kind, name)?),
    })
}

/// Whether a move aimed this way (`kind`) at its user's own place fails, as it can be once
/// a swap has put its user where its target was: Showdown's `getTarget` aims it at nobody
/// if it's aimed at one Pokémon other than its user, unless it's a two-turn move's strike.
fn aimed_at_self_fails(battle: &Battle<'_>, user: PokemonId, kind: MoveTarget) -> bool {
    matches!(
        kind,
        MoveTarget::AdjacentAlly | MoveTarget::Any | MoveTarget::Normal
    ) && !battle
        .state
        .pokemon(user)
        .volatiles()
        .contains("twoturnmove")
}

/// Who the move `id`, aimed at one Pokémon, hits: as [`land`], except that a move that
/// lands in a later turn, as Future Sight does, keeps a target that has fainted, as
/// Showdown's `getMoveTargets` does for a move with the `futuremove` flag.
fn land_aimed(battle: &Battle<'_>, id: MoveId, target: Option<PokemonId>) -> Aim {
    let future = battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Futuremove);
    match target {
        Some(target) if future => Aim::at(target),
        target => land(battle, target),
    }
}

/// Who a move aimed at one Pokémon hits: nobody if it's aimed at nobody, or at a
/// Pokémon that has fainted, as Showdown's `getMoveTargets`.
pub(crate) fn land(battle: &Battle<'_>, target: Option<PokemonId>) -> Aim {
    match target {
        Some(target) if !battle.fainted(target) => Aim::at(target),
        shown => Aim::nobody(shown),
    }
}

/// Whom Showdown's `getRandomTarget` aims a move at when its chosen target can't be:
/// its user, if the move can be aimed at it; a partner, at random, if it's aimed only at
/// one; otherwise a foe that hasn't fainted, at random, or the foe on the left if none
/// is left.
pub(crate) fn random_target(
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
pub(crate) fn pick(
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
pub(crate) fn on_the_left(battle: &Battle<'_>, user: PokemonId) -> Result<PokemonId, StepError> {
    battle
        .state
        .at(Position::new(user.side.foe(), Slot::A))
        .ok_or(StepError::Unported(Cow::Borrowed(
            "a move aimed at an empty position",
        )))
}
