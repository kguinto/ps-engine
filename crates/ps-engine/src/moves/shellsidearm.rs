//! Shell Side Arm: physical, and making contact, against a target it would hurt more
//! that way, otherwise special; a tie is settled at random.
//!
//! Its own `onModifyMove`, as it's used (`modify_move.rs`), works out a rough damage for
//! each category from its user's attacking stat and its target's defending stat, with
//! their stages, as `getStat` gives them with no other effect's changes: Wonder Room
//! swaps the defending stats, stages and all, and Unaware can leave the stages out
//! (`modify_boost.rs`). Each is `⌊⌊⌊22 × 90 × attack⌋ / defense⌋ / 50⌋` at level 50.
//! The move becomes physical, and makes contact, if that's higher, or on a tie half the
//! time, by the roll `t3:p1a:shellsidearm:physical`, named after its use. With no target
//! it stays special.
//!
//! Then, against anyone but an ally, its own `onPrepareHit` marks its line with the
//! category, `[anim] Shell Side Arm Physical`, and each hit says it with a hint,
//! `-hint|Physical Shell Side Arm`, as its `onHit` does, or its `onAfterSubDamage` for a
//! hit a substitute takes.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::modify_boost::{self, Active};
use crate::modify_move::ModifyMove;
use crate::moves::{AttackHooks, Usable, wonderroom};
use crate::speed::staged;
use crate::{
    Arg, BoostStat, Effect, EffectMoment, LineKind, Moment, PokemonId, Question, RollId, StepError,
    Tag,
};
use ps_data::{MoveCategory, StatIdExceptHp};

/// Its own handlers in the events.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, user, target, usable| choose(battle, user, target, usable),
    }),
    after_sub_damage: Some(|battle, target| {
        hint(battle, target);
        Ok(())
    }),
    ..Hooks::NONE
};

/// What it does beyond its data as it hits.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    hit: Some(|battle, _, target| {
        hint(battle, target);
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Its `onModifyMove`: picks its category against `target`.
fn choose(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: Option<PokemonId>,
    usable: &mut Usable,
) -> Result<bool, StepError> {
    let Some(target) = target else {
        return Ok(true);
    };
    let active = Active { user, target };
    let rough = |battle: &Battle<'_>, attack, defense| {
        let attack = stat(battle, user, attack, active);
        let defense = stat(battle, target, defense, active).max(1);
        22 * 90 * attack / defense / 50
    };
    let physical = rough(battle, StatIdExceptHp::Atk, StatIdExceptHp::Def);
    let special = rough(battle, StatIdExceptHp::Spa, StatIdExceptHp::Spd);
    let physical = physical > special || (physical == special && roll(battle, user, usable)?);
    if physical {
        usable.category = MoveCategory::Physical;
        usable.contact = true;
        if let Some(active) = &mut battle.active_move {
            active.category = MoveCategory::Physical;
        }
    }
    Ok(true)
}

/// Whether a tie goes the physical way, half the time.
fn roll(battle: &mut Battle<'_>, user: PokemonId, usable: &Usable) -> Result<bool, StepError> {
    let position = battle
        .state
        .position(user)
        .expect("a move's user is on the field");
    let effect = Effect::Move(usable.id).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect,
            target: None,
            hit: None,
            stage: None,
        }),
        // The use was counted as it started.
        occurrence: battle.next_use(position, effect) - 1,
        question: Question::Physical,
    };
    battle.dice.chance(name, 1, 2)
}

/// A Pokémon's stat with its stage, as Showdown's `getStat` with no other effect's
/// changes. Wonder Room swaps the defending stats before anything else.
fn stat(battle: &Battle<'_>, pokemon: PokemonId, stat: StatIdExceptHp, active: Active) -> u32 {
    let stat = if wonderroom::on(battle) {
        wonderroom::swapped(stat)
    } else {
        stat
    };
    let held = battle.state.pokemon(pokemon);
    let boosts = modify_boost::modified(battle, pokemon, *held.boosts(), active);
    let table = held.stats();
    let (value, boosted) = match stat {
        StatIdExceptHp::Atk => (table.atk, BoostStat::Atk),
        StatIdExceptHp::Def => (table.def, BoostStat::Def),
        StatIdExceptHp::Spa => (table.spa, BoostStat::Spa),
        StatIdExceptHp::Spd => (table.spd, BoostStat::Spd),
        StatIdExceptHp::Spe => (table.spe, BoostStat::Spe),
    };
    let stage = boosts.get(boosted);
    u32::try_from(staged(i32::from(value), i32::from(stage))).expect("stats aren't negative")
}

/// Its `onPrepareHit`: marks its line with its category, unless it's aimed at an ally.
///
/// # Errors
///
/// If the move's line can't be found.
pub(super) fn prepare_hit(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &mut Usable,
    target: Option<PokemonId>,
    _: u8,
) -> Result<bool, StepError> {
    if target.is_some_and(|target| target.side != user.side) {
        let anim = format!("Shell Side Arm {}", name(usable.category));
        battle.attr_last_move(Tag::Anim, Some(Arg::Text(anim.into())))?;
    }
    Ok(true)
}

/// Its `onHit` and `onAfterSubDamage`: hints at its category, unless its target is an
/// ally.
fn hint(battle: &mut Battle<'_>, target: PokemonId) {
    let Some(active) = battle.active_move else {
        return;
    };
    if active.user.side != target.side {
        let text = format!("{} Shell Side Arm", name(active.category));
        battle.add(LineKind::Hint, vec![Arg::Text(text.into())]);
    }
}

const fn name(category: MoveCategory) -> &'static str {
    match category {
        MoveCategory::Physical => "Physical",
        _ => "Special",
    }
}
