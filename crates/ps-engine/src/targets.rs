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
//! that pick once the move is sure to be used, after the checks that can stop it, the
//! roll `t1:p1a:bodyslam:target`, among the foes left then. That gives Showdown's result,
//! as Showdown picks again if the foe it picked has fainted, and the harness names
//! Showdown's last pick, but only for a move that's used: a move stopped by sleep or a
//! flinch picks nobody. A move aimed at a partner is aimed at it as the choice is made
//! (`turn_choice.rs`).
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
//! A move aimed at random, as Outrage is, picks a foe each time it's used, the roll
//! `t1:p1a:outrage:target`, unless it keeps its target, as it does for a user with
//! Stalwart, which Showdown's `getTarget` asks for by name before anything changes the
//! move. Then a locked move strikes the Pokémon now where it was aimed last, if it can be
//! aimed at, even one that replaced a foe that fainted, and a move chosen afresh picks a
//! foe once it's sure to be used ([`aimed_late`]).
//!
//! A move's own `onModifyMove` can make it a move aimed at random, as Curse's does for a
//! Ghost type aimed at its partner. Showdown then picks a foe for it in `useMoveInner`,
//! after the checks that can stop it ([`aim_again_at_random`]).
//!
//! A move aimed its own way (`scripted`), as Counter and Comeuppance are, is aimed as
//! `scripted_target.rs` says.
//!
//! Dragon Darts is aimed in a way of its own, at its target and the target's partner
//! (`smart_target.rs`).
//!
//! Showdown's `getRandomTarget`, which picks a target when the one chosen can't be had,
//! is in `random_target.rs`.
//!
//! Champions treats a Pokémon inside its partner's mouth through Commander
//! (`conditions/commanding.rs`) as it treats one that has fainted: a move aimed at it as a
//! foe is aimed at another foe at random, one aimed at it as a partner fails, and no
//! random pick, spread move or move aimed at its user and partners includes it.

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::move_drawing::Undrawn;
use crate::moves;
pub(crate) use crate::random_target::{on_the_left, pick, random_target, reachable_foes};
use crate::scripted_target;
use crate::smart_target;
use crate::spread_target;
use crate::swap_position;
use crate::{
    AbilityId, EffectMoment, GameType, Moment, MoveId, MoveTarget, PokemonId, Position, Question,
    RollId, StepError,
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

/// Whether a move is aimed only once its user is sure to use it, after the checks that
/// can stop it, as sleep and a flinch can: in doubles, one aimed its own way
/// (`scripted_target.rs`), one aimed at a single Pokémon that the automatic choice
/// left without a target, or one aimed at random, as Outrage is, chosen afresh by a user
/// with Stalwart, which keeps its target ([`kept_target`]). Showdown picks a foe for each
/// as the choice is made, and picks again as the move starts only if that foe has
/// fainted. The harness names the first pick only if the move is used, so a move stopped
/// before then picks no foe here, where Showdown's pick changes nothing.
pub(crate) fn aimed_late(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
) -> bool {
    if battle.state.game_type() != GameType::Doubles {
        return false;
    }
    match moves::target_type(battle.patch, battle.state.pokemon(user), id) {
        MoveTarget::Scripted => true,
        MoveTarget::Normal | MoveTarget::Any | MoveTarget::AdjacentFoe => chosen.is_none(),
        MoveTarget::RandomNormal => {
            chosen.is_none() && swap_position::keeps_target(battle, user, id)
        }
        _ => false,
    }
}

/// Who a move is aimed at. `original` is the Pokémon that was at the chosen position as
/// the choice was made, if the action notes one ([`MoveAction::original_target`]).
/// `occurrence` is which use of the move this will be this turn, for the names of its
/// rolls.
///
/// # Errors
///
/// If a roll can't be made.
///
/// [`MoveAction::original_target`]: crate::use_move::MoveAction::original_target
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    original: Option<PokemonId>,
    occurrence: u8,
) -> Result<Aim, StepError> {
    aim_as(battle, user, id, chosen, original, occurrence, false)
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
    aim_as(battle, user, id, None, None, occurrence, true)
}

/// Who a move is aimed at, `called` from inside another or not.
fn aim_as(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    original: Option<PokemonId>,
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
    let roll =
        |battle: &Battle<'_>, question| roll_name(battle, position, id, occurrence, question);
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
    // whatever was chosen, unless it keeps its target and that one is still there.
    let target = if kind == MoveTarget::RandomNormal {
        match kept_target(battle, user, id, chosen, original) {
            Some(kept) => Some(kept),
            None => random_target(battle, user, kind, name)?,
        }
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

/// The name of a roll in aiming the `occurrence`th use this turn of the move `id` by the
/// Pokémon at `position`, as `t1:p1a:bodyslam:target`.
fn roll_name(
    battle: &Battle<'_>,
    position: Position,
    id: MoveId,
    occurrence: u8,
    question: Question,
) -> RollId {
    RollId {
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
    }
}

/// Aims a move again, at a foe at random, once its own `onModifyMove` has made it a move
/// aimed at random, as Curse's does for a Ghost type aimed at its partner: Showdown's
/// `useMoveInner` calls `getRandomTarget` then, after the checks that can stop the move,
/// the roll `t1:p1a:curse:target`. `occurrence` is which use of the move this is in the
/// turn.
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn aim_again_at_random(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    occurrence: u8,
) -> Result<Aim, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let kind = MoveTarget::RandomNormal;
    let name = roll_name(battle, position, id, occurrence, Question::Target);
    let target = random_target(battle, user, kind, name)?;
    let mut aim = land_aimed(battle, id, target);
    aim.undrawn = target.map(|target| Undrawn {
        aimed: kind,
        target,
        fainted_partner: false,
        smart: false,
    });
    Ok(aim)
}

/// The target a move aimed at random keeps, with no pick: the Pokémon at `chosen`, the
/// position a locked move such as Outrage was aimed at last (`turn_choice.rs`), if the
/// move keeps its target, as it does for a user with Stalwart, and that Pokémon can still
/// be aimed at. Showdown's `getTarget` keeps the action's `originalTarget` then: whoever
/// was in that position as the choice was made, `original`, such as a foe that replaced
/// one that fainted at the end of the last turn. If another Pokémon has come in there
/// since, as after U-turn or a switch the foe chose, the one Showdown aimed at isn't on
/// the field, so it picks at random, and so does this.
fn kept_target(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    chosen: Option<Position>,
    original: Option<PokemonId>,
) -> Option<PokemonId> {
    if !swap_position::keeps_target(battle, user, id) {
        return None;
    }
    battle
        .state
        .at(chosen?)
        .filter(|&target| original.is_none_or(|original| original == target))
        .filter(|&target| !commanding::out_of_reach(battle, target))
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
        .filter(|&id| {
            id.side == user.side
                && battle.state.pokemon(id).hp() > 0
                && !commanding::is_commanding(battle, id)
        })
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
        Some(target) if !commanding::out_of_reach(battle, target) => Ok(Some(target)),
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
        Some(target) if !commanding::out_of_reach(battle, target) => Aim::at(target),
        shown => Aim::nobody(shown),
    }
}
