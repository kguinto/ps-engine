//! Curse, which is a different move for a Ghost type.
//!
//! Used by a Pokémon that isn't a Ghost type, it lowers its Speed and raises its Attack
//! and Defense, in that order, with no roll. Champions' Curse does it in its own code
//! (`onHit`), so a stat that can't go any further says so, as with any status move's,
//! and the move fails, with `-fail`, if none of the three can change.
//!
//! Used by a Ghost type, it fails if its target is cursed already (its own `onTryHit`).
//! Otherwise its user loses half its maximum HP, rounded down, with a plain `-damage`
//! line, as Showdown's `directDamage`, which nothing can change and which can knock it
//! out; then its target is cursed: `-start|p2a: Snorlax|Curse|[of] p1a: Gengar`. The
//! curse takes a quarter of its holder's maximum HP, at least 1, in step 12 of the end
//! of each turn (`end_of_turn.rs`): `-damage|p2a: Snorlax|177/235|[from] Curse`. It
//! lasts while its holder is on the field, and Baton Pass passes it on.
//!
//! Whom it's aimed at depends on its user's types. A Pokémon that isn't a Ghost type as
//! it chooses Curse aims it at itself (`moves::target_type`), as Showdown's queue sets
//! the target to the user's own position then ([`chosen_target`]), and it stays aimed at
//! the user even if the user has become a Ghost type by the time it's used. A Ghost type
//! that has stopped being one by then aims it at itself too. A Ghost type that aims it at
//! its partner's place, even one that a swap, as Ally Switch makes, has since made its
//! own, or that Instruct makes use again a Curse it aimed at itself before it was a
//! Ghost type ([`aimed_kind`]), has it aimed at a foe at random instead, as its
//! `onModifyMove` does ([`EVENTS`]), once nothing can stop the move, just before its
//! `move` line: the roll `t1:p1a:curse:target`, which a Ghost type that hurts itself in
//! confusion never makes. And a Ghost type whose Curse is aimed at itself or its
//! partner as it hits, as one that became a Ghost type after choosing it, or through
//! Protean as it's used, curses a foe at random instead, after losing its HP, named the
//! same way. A foe cursed already is
//! cursed again then, as a new condition.
//!
//! The Showdown each patch before 2026.9.9 is checked against has the base game's Curse
//! instead ([`base_hit`]): changing a user's stats rolls, never fails, and in doubles
//! aims the move at a foe at random as it's chosen, and a Ghost type's curse starts
//! before its user loses HP.
//!
//! It also holds the state struct [`Curse`], which the matching variant of
//! [`Volatile`] wraps.

use super::{MoveHooks, OwnTryHit};
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::moves::HitOutcome;
use crate::targets;
use crate::trace::Bearer;
use crate::{
    Arg, BoostStat, Effect, EffectMoment, GameType, LineKind, Moment, MoveId, MoveTarget, PatchId,
    PokemonId, Position, Question, RollId, RollTarget, StepError, TypeName, Visibility,
};
use serde::{Deserialize, Serialize};

/// Its id, which its condition shares.
const ID: &str = "curse";

/// The first patch whose Showdown has Champions' own Curse, and aims a Curse chosen by a
/// Pokémon that isn't a Ghost type at its user as it's chosen.
const CHAMPIONS_CURSE_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// The changes, in the order Showdown makes them.
const CHANGES: [(BoostStat, i8); 3] = [
    (BoostStat::Spe, -1),
    (BoostStat::Atk, 1),
    (BoostStat::Def, 1),
];

fn id() -> MoveId {
    MoveId::new(ID).expect("Curse is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

fn ghost(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .types()
        .contains(&TypeName::Ghost)
}

fn cursed(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Curse>()
        .is_some()
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, user, target| {
        !(ghost(battle, user) && cursed(battle, target))
    })),
    hit: |battle, user, target| {
        if battle.state.patch() < CHAMPIONS_CURSE_FROM {
            return base_hit(battle, user, target).map(HitOutcome::from);
        }
        if !ghost(battle, user) {
            return battle
                .boost(user, &CHANGES, Some(user), effect(), false)
                .map(HitOutcome::from);
        }
        lose_half(battle, user);
        let target = if target.side == user.side {
            let name = target_roll(battle, user);
            match targets::random_target(battle, user, MoveTarget::Normal, name)? {
                Some(foe) => foe,
                None => return Ok(HitOutcome::Failed),
            }
        } else {
            target
        };
        battle.remove_condition(At::Volatile(target, ID));
        start_curse(battle, user, target)?;
        Ok(HitOutcome::Did)
    },
};

/// Curses `target`, as `user`'s Curse, unless it has fainted or its effects refuse it.
fn start_curse(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
) -> Result<(), StepError> {
    if battle.state.pokemon(target).hp() == 0
        || battle
            .volatile_refused(target, ID, user, effect())?
            .is_some()
    {
        return Ok(());
    }
    battle.start_volatile(target, Volatile::Curse(Curse {}), None);
    let of = battle.pokemon_arg(user);
    let args = vec![
        battle.pokemon_arg(target),
        Arg::BareEffect(effect()),
        Arg::of(of),
    ];
    battle.add(LineKind::VolatileStart, args);
    Ok(())
}

/// The base game's Curse, which the Showdown each patch before [`CHAMPIONS_CURSE_FROM`]
/// is checked against has. For a user that isn't a Ghost type, its `onTryHit` swaps the
/// curse for a `self` effect that changes the user's stats, which rolls a number from
/// 100 as any such effect does, even though it always happens: `t1:p1a:curse:self:effect`.
/// A stat that can't go any further says nothing, and the move doesn't fail. In doubles
/// Showdown's queue aimed the move at a foe at random as it was chosen, as its data aims
/// it at a foe, the roll `t1:p1a:curse:target`, which changes nothing else; the engine
/// makes it as the move hits, among the foes left then, as for any move chosen without
/// a target (`targets.rs`). For a Ghost type, the curse starts first, then the user
/// loses half its HP, and there's no second pick at random as it hits.
fn base_hit(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    if ghost(battle, user) {
        start_curse(battle, user, target)?;
        lose_half(battle, user);
        return Ok(true);
    }
    let name = target_roll(battle, user);
    if battle.state.game_type() == GameType::Doubles {
        targets::random_target(battle, user, MoveTarget::Normal, name)?;
    }
    let mut own = name;
    if let Moment::Effect(moment) = &mut own.moment {
        moment.target = Some(RollTarget::User);
    }
    own.question = Question::SideEffect;
    if battle.dice.chance(own, 100, 100)? {
        battle.boost(user, &CHANGES, Some(user), effect(), true)?;
    }
    Ok(true)
}

/// What the condition does: it takes a quarter of its holder's maximum HP at the end of
/// each turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(12),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                let max = u32::from(battle.state.pokemon(holder).stats().hp);
                let amount = crate::arithmetic::hp_share(max, 1, 4);
                battle.damage_by_move_condition(holder, amount, id())?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Takes half its maximum HP, rounded down and at least 1, from a Ghost type using Curse,
/// as Showdown's `directDamage`: nothing can change it, and it can knock the user out,
/// by the move.
fn lose_half(battle: &mut Battle<'_>, user: PokemonId) {
    let pokemon = battle.state.pokemon(user);
    if pokemon.hp() == 0 {
        return;
    }
    let amount = (pokemon.stats().hp / 2).max(1);
    let hp = pokemon.hp().saturating_sub(amount);
    battle.set_hp(user, hp);
    if hp == 0 {
        battle.queue_faint(user, Some(user), true);
    }
    let args = vec![battle.pokemon_arg(user), Arg::Hp(battle.hp_info(user))];
    battle.add_with_hp(user, LineKind::Damage, args);
}

/// The name of the roll for a foe picked at random for this use of Curse, as it hits.
fn target_roll(battle: &Battle<'_>, user: PokemonId) -> RollId {
    let position = battle
        .state
        .position(user)
        .expect("a move's user is on the field as it hits");
    let name = effect().name();
    RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: name,
            target: None,
            hit: None,
            stage: None,
        }),
        // The use was counted as it started.
        occurrence: battle.next_use(position, name) - 1,
        question: Question::Target,
    }
}

/// How Curse is aimed as it's used, where that isn't how [`target_type`] has it for its
/// user's types then, which is only for a Ghost type that chose Curse before it was one:
/// at itself. `None` for any other move or case. One aimed at its partner is aimed there
/// until its `onModifyMove` ([`EVENTS`]).
///
/// Showdown's queue makes a Curse chosen by a Pokémon that isn't a Ghost type a move aimed
/// at its user for good, so it's told apart by who was at its target as it was chosen,
/// `original`: the user itself ([`chosen_target`]), wherever the user is now. A Ghost type
/// can't choose its own position, so one aimed at its partner's that a swap, as Ally
/// Switch makes, has made the user's own is still aimed there, as a move that can't be
/// aimed at its user: Showdown's `getTarget` finds no target, and the `onModifyMove`
/// aims it at a foe at random.
///
/// An action a move `added`, as Instruct does, is aimed where the Curse was last aimed,
/// the user's own position for one it chose before it was a Ghost type, but Showdown's
/// queue resolves it only as it's added, when the user is a Ghost type already, so it
/// stays a move that can't be aimed at its user, aimed at a foe at random the same way.
/// Unless its user keeps its target, as with Stalwart: then `getTarget` gives back the
/// Pokémon noted at the target, the user itself, as for one aimed at itself.
///
/// [`target_type`]: super::target_type
pub(crate) fn aimed_kind(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    original: Option<PokemonId>,
    added: bool,
) -> Option<MoveTarget> {
    if id.as_str() != ID || !ghost(battle, user) {
        return None;
    }
    let at_user =
        original == Some(user) && (!added || crate::swap_position::keeps_target(battle, user, id));
    at_user.then_some(MoveTarget::Self_)
}

/// What it does at the moments the event runner runs: its `onModifyMove`, which makes a
/// Ghost type's Curse a move aimed at a foe at random if it's aimed at the user's partner,
/// or at nobody, so `use_move.rs` aims it again. Champions' leaves one aimed at its user
/// as it is, where the base game's makes it random too.
pub(super) const EVENTS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, user, target, usable| {
            let partner = |target: PokemonId| {
                target.side == user.side
                    && (target != user || battle.state.patch() < CHAMPIONS_CURSE_FROM)
            };
            if ghost(battle, user) && target.is_none_or(partner) {
                usable.target = MoveTarget::RandomNormal;
            }
            Ok(true)
        },
    }),
    ..Hooks::NONE
};

/// The target a choice of a move aimed `kind` records: for Curse aimed at its user, the
/// user's own position, as Showdown's queue sets it from [`CHAMPIONS_CURSE_FROM`], which
/// keeps it aimed there if the user becomes a Ghost type before it's used; otherwise
/// `chosen`. Before then, Showdown's queue aims it at a foe at random, which a Ghost type
/// by then curses (`targets.rs`).
pub(crate) fn chosen_target(
    battle: &Battle<'_>,
    id: MoveId,
    kind: Option<MoveTarget>,
    position: Position,
    chosen: Option<Position>,
) -> Option<Position> {
    if id.as_str() == ID
        && kind == Some(MoveTarget::Self_)
        && battle.state.patch() >= CHAMPIONS_CURSE_FROM
    {
        Some(position)
    } else {
        chosen
    }
}

/// Curse's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Curse {}
