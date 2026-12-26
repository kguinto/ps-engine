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
//! its partner has it aimed at a foe at random instead, before its `move` line, as
//! Champions' `onModifyMove` does ([`aimed_kind`]): the roll `t1:p1a:curse:target`. And a
//! Ghost type whose Curse is aimed at itself or its partner as it hits, as one that became
//! a Ghost type after choosing it, or through Protean as it's used, curses a foe at
//! random instead, after losing its HP, named the same way. A foe cursed already is
//! cursed again then, as a new condition.
//!
//! It also holds the state struct [`Curse`], which the matching variant of
//! [`Volatile`] wraps.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::targets;
use crate::trace::Bearer;
use crate::{
    Arg, BoostStat, Effect, EffectMoment, LineKind, Moment, MoveId, MoveTarget, PokemonId,
    Position, Question, RollId, TypeName, Visibility,
};
use serde::{Deserialize, Serialize};

/// Its id, which its condition shares.
const ID: &str = "curse";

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
    try_hit: Some(|battle, user, target| !(ghost(battle, user) && cursed(battle, target))),
    hit: |battle, user, target| {
        if !ghost(battle, user) {
            return battle.boost(user, &CHANGES, Some(user), effect(), false);
        }
        lose_half(battle, user);
        let target = if target.side == user.side {
            let name = target_roll(battle, user);
            match targets::random_target(battle, user, MoveTarget::Normal, name)? {
                Some(foe) => foe,
                None => return Ok(false),
            }
        } else {
            target
        };
        battle.remove_condition(At::Volatile(target, ID));
        if battle.state.pokemon(target).hp() == 0
            || battle
                .volatile_refused(target, ID, user, effect())?
                .is_some()
        {
            return Ok(true);
        }
        battle.start_volatile(target, Volatile::Curse(Curse {}), None);
        let of = battle.pokemon_arg(user);
        let args = vec![
            battle.pokemon_arg(target),
            Arg::BareEffect(effect()),
            Arg::of(of),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(true)
    },
};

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
/// user's types then, which is only for a Ghost type: at itself if it chose Curse before
/// it was one, and at a foe at random if it aimed it at its partner, as Champions'
/// `onModifyMove` has it. `None` for any other move or case.
///
/// [`target_type`]: super::target_type
pub(crate) fn aimed_kind(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
    position: Position,
    chosen: Option<Position>,
) -> Option<MoveTarget> {
    if id.as_str() != ID || !ghost(battle, user) {
        return None;
    }
    match chosen {
        Some(at) if at == position => Some(MoveTarget::Self_),
        Some(at) if at.side == position.side => Some(MoveTarget::RandomNormal),
        _ => None,
    }
}

/// The target a choice of a move aimed `kind` records: for Curse aimed at its user, the
/// user's own position, as Showdown's queue sets it, which keeps it aimed there if the
/// user becomes a Ghost type before it's used; otherwise `chosen`.
pub(crate) fn chosen_target(
    id: MoveId,
    kind: Option<MoveTarget>,
    position: Position,
    chosen: Option<Position>,
) -> Option<Position> {
    if id.as_str() == ID && kind == Some(MoveTarget::Self_) {
        Some(position)
    } else {
        chosen
    }
}

/// Curse's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Curse {}
