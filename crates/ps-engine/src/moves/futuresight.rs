//! Future Sight: an attack that lands on its target's slot at the end of the turn after
//! next, on whoever is there then.
//!
//! As it's used, the move hits nobody. Its `onTry` puts a condition on the target's slot,
//! Showdown's `futuremove` ([`FutureMove`]), and writes `-start` for its user. That fails,
//! with `-fail`, if the slot has one already. Either way, it rolls nothing then, and it
//! ignores the target's types, so it can be used at a Dark type. Showdown keeps the turn
//! it lands at, from its own count of turns that starts at 0 and wraps at 256: one used
//! on turn 255 or later never lands, which a hint says, as it says when such a stuck
//! attack makes another fail. Before patch 2026.9.9, Showdown's condition has no
//! `onRestart`, so the second hint isn't given, and the first is given from turn 253,
//! though an attack used on turn 253 or 254 still lands.
//!
//! The condition acts at step 3 of the end of the turn, ordered by the Speed of whoever
//! is in the slot, even if that Pokémon has fainted. Once its turn has come, it's taken
//! away and the attack lands, as Showdown's `onEnd`: on nobody, with a hint, if whoever
//! is in the slot has fainted or is the attack's own user, who may have come back there.
//! Otherwise it writes `-end`, and in the Showdown each patch before 2026.9.9 is checked
//! against, takes away the target's Protect and Endure, so Endure can't save it. Then it
//! hits as Showdown's `trySpreadMoveHit` does, with a
//! move made from the data Future Sight saved, which has no code and doesn't ignore types.
//! It goes through the steps of a hit (`hit_steps.rs`), so it rolls for accuracy, a
//! critical hit and damage then, with its user's stats and stat stages as they are now:
//! a user that has left the field has lost its stages. Nothing that changes a move as
//! it's used acts on it, as Mold Breaker, or King's Rock and Stench, which add a chance
//! to flinch (`side_effects.rs`). Then, if its user is still on the field, its Life Orb
//! hurts it, whether or not the attack hit (`effects.rs`). Pokémon it knocks out faint
//! after the hit, and the battle can end there.
//!
//! Its rolls are named after the position its user was in when it used it, as Showdown's
//! `sourceSlot`, counted as another use of the move that turn:
//! `t3:p2a:futuresight#2:p1a:damage` if `p2a` used it this turn too, as it can at another
//! slot.
//!
//! Showdown makes the hit get past the target's substitute and its side's screens if its
//! user has Infiltrator (`effects/abilities/infiltrator.rs`), and makes it a Normal move
//! if its user has Normalize, as `hasAbility` says: only while the user is on the field,
//! since one off it, fainted or not, has its ability ignored. Normalize isn't ported, so
//! the battle stops there, naming it, if the user is still on the field.

use std::borrow::Cow;

use super::{AttackHooks, IgnoredImmunity, Usable};
use crate::Visibility;
use crate::after_move_secondary_self::{self, Used};
use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::conditions::{
    At, ConditionHooks, ConditionKind, ConditionResidual, FutureMove, SlotCondition,
};
use crate::hit_steps;
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{
    Arg, Effect, Handler, LineKind, Moment, MoveId, PatchId, PokemonId, Position, Question, RollId,
    StepError,
};

/// The first patch whose Showdown leaves the target's Protect and Endure alone as the
/// attack lands.
const GUARDS_KEPT_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// The first patch whose Showdown gives the condition an `onRestart`, with its hint for
/// a stuck attack, and whose `onStart` hints that the attack will never land only from
/// [`NEVER`] rather than from [`OLD_HINT_FROM`].
const RESTART_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// The turn to land from which Showdown's `onStart` hints, before [`RESTART_FROM`],
/// that the attack will never land, though one used on turn 253 or 254 still does. It's
/// compared with the condition's `ending_turn`, which is the turn it's used on plus 1,
/// so 254 means used on turn 253.
const OLD_HINT_FROM: u16 = 254;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    instead: Some(foresee),
    ..AttackHooks::NONE
};

/// What the condition on the slot does: it acts at step 3 of the end of the turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: Some(ConditionResidual {
        order: Some(3),
        sub_order: 3,
        run: Some(|battle, bearer| match bearer {
            Bearer::Slot(position) => residual(battle, position),
            _ => unreachable!("Future Sight's condition is on a slot"),
        }),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

fn id() -> MoveId {
    MoveId::new("futuresight").expect("Future Sight is a move")
}

fn condition_effect() -> Effect {
    Effect::Condition(crate::ConditionId::new("futuremove").expect("a condition"))
}

/// Showdown's first turn it can't land on: it counts turns in 8 bits.
const NEVER: u16 = 256;

/// Its `onTry`: marks the target's slot, unless it's marked already.
fn foresee(battle: &mut Battle<'_>, user: PokemonId, target: PokemonId) -> Option<Refusal> {
    let slot = battle
        .state
        .position(target)
        .expect("a move's target is on the field");
    let source_slot = battle
        .state
        .position(user)
        .expect("a move's user is on the field");
    let bearer = Bearer::Slot(slot);
    let marked = battle
        .state
        .side(slot.side)
        .slot_conditions(slot.slot)
        .get::<FutureMove>()
        .copied();
    if let Some(marked) = marked {
        // Before 2026.9.9 the condition has no `onRestart`, so adding it again just fails.
        if battle.state.patch() < RESTART_FROM {
            return Some(Refusal::Loud);
        }
        battle.trace_handler(condition_effect(), bearer, Handler::Restart);
        if marked.ending_turn >= NEVER {
            hint(
                battle,
                "A previous future attack is stuck on this slot and will never resolve.",
            );
        }
        return Some(Refusal::Loud);
    }
    // Showdown's `(this.turn - 1) + 2`.
    let ending_turn = battle.state.turn().saturating_add(1);
    let state = FutureMove {
        source: user,
        source_slot,
        ending_turn,
    };
    battle.start_slot_condition(slot, SlotCondition::FutureMove(state), None);
    battle.trace_handler(condition_effect(), bearer, Handler::Start);
    let hinted_from = if battle.state.patch() < RESTART_FROM {
        OLD_HINT_FROM
    } else {
        NEVER
    };
    if ending_turn >= hinted_from {
        hint(
            battle,
            "In Gen 8+, Future attacks will never resolve when used on the 255th turn or later.",
        );
    }
    battle.add_start(user, Arg::Effect(Effect::Move(id())));
    None
}

fn hint(battle: &mut Battle<'_>, text: &'static str) {
    battle.add(LineKind::Hint, vec![Arg::Text(text.into())]);
}

/// Its `onResidual`: once its turn has come, takes the condition away, and the attack
/// lands.
fn residual(battle: &mut Battle<'_>, slot: Position) -> Result<(), StepError> {
    let Some(state) = battle
        .state
        .side(slot.side)
        .slot_conditions(slot.slot)
        .get::<FutureMove>()
        .copied()
    else {
        return Ok(());
    };
    // Showdown's `getOverflowedTurnCount`.
    let count = battle.state.turn().wrapping_sub(1) % NEVER;
    if count < state.ending_turn {
        return Ok(());
    }
    let id = SlotCondition::FutureMove(state).id();
    battle.remove_condition(At::Slot(slot, id));
    land(battle, slot, state)
}

/// Says the attack has come for `target`, with `-end`, and takes away its Protect and
/// Endure, saying nothing, as the Showdown each patch before [`GUARDS_KEPT_FROM`] is
/// checked against does, so Endure doesn't keep it from fainting.
fn arrive(battle: &mut Battle<'_>, target: PokemonId) {
    let args = vec![battle.pokemon_arg(target), Arg::Effect(Effect::Move(id()))];
    battle.add(LineKind::VolatileEnd, args);
    if battle.state.patch() < GUARDS_KEPT_FROM {
        battle.remove_condition(At::Volatile(target, "protect"));
        battle.remove_condition(At::Volatile(target, "endure"));
    }
}

/// Its `onEnd`: the attack lands on whoever is in the slot.
fn land(battle: &mut Battle<'_>, slot: Position, state: FutureMove) -> Result<(), StepError> {
    battle.trace_handler(condition_effect(), Bearer::Slot(slot), Handler::End);
    let target = battle
        .state
        .at(slot)
        .expect("every slot has a Pokémon in battle");
    let source = state.source;
    if battle.fainted(target) || target == source {
        let whom = if battle.fainted(target) {
            "fainted"
        } else {
            "the user"
        };
        let text = format!("Future Sight did not hit because the target is {whom}.");
        battle.add(LineKind::Hint, vec![Arg::Text(text.into())]);
        return Ok(());
    }
    arrive(battle, target);
    let source_active = battle.state.position(source).is_some() && !battle.fainted(source);
    let has = |ability: &str| source_active && battle.ability_works(source, ability);
    // Unreachable in Champions: no species in ps-data has Normalize, for any patch, so no
    // Pokémon has it, nor can copy it (Trace, Role Play, Skill Swap...).
    if has("normalize") {
        let name = &battle.patch.abilities["normalize"].name;
        return Err(StepError::Unported(Cow::Owned(format!("ability: {name}"))));
    }
    // Showdown marks the hit as getting past substitutes and screens if its user, still
    // on the field, has Infiltrator (`effects/abilities/infiltrator.rs`).
    let infiltrates = has("infiltrator");

    let usable = landing_hit(battle);
    battle.start_landing_move(source, id(), infiltrates);
    let name = Effect::Move(id()).name();
    let occurrence = battle.count_use(state.source_slot, name);
    let accuracy = |battle: &Battle<'_>, target| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(attack::moment(
            battle,
            state.source_slot,
            name,
            source,
            target,
            None,
        )),
        occurrence,
        question: Question::Accuracy,
    };
    let mut smart = false;
    let reached = hit_steps::reached(
        battle,
        &usable,
        source,
        &[target],
        false,
        &mut smart,
        accuracy,
    )?;
    let hit = Attack {
        usable: &usable,
        user: source,
        position: state.source_slot,
        targets: reached.targets,
        aimed_at: target,
        spread: false,
        smart: false,
        occurrence,
    };
    attack::run(battle, &hit)?;
    if battle.state.position(source).is_some() && !battle.fainted(source) {
        let used = Used {
            usable: &usable,
            target,
            targets: &[target],
            total_damage: 0,
        };
        after_move_secondary_self::life_orb_after_landing(battle, source, &used)?;
    }
    battle.clear_active_move();
    if !battle.state.ended() {
        battle.check_win(None);
    }
    Ok(())
}

/// The attack that lands, built from the move's data alone, as Showdown builds it from
/// what it saved when the move was used, with no `ModifyMove`.
fn landing_hit(battle: &Battle<'_>) -> Usable {
    let data = battle.patch.moves[id().as_str()];
    Usable {
        id: id(),
        data,
        hooks: None,
        attack: None,
        kind: Some(data.r#type),
        category: data.category,
        target: data.target,
        type_changer: None,
        ignored_immunity: IgnoredImmunity::None,
        ignores_evasion: data.ignore_evasion == Some(true),
        contact: data.flags.contains(&ps_data::MoveFlag::Contact),
        multihit: data.multihit,
        multiaccuracy: data.multiaccuracy == Some(true),
        parental_bond: false,
        added_secondaries: Vec::new(),
        allies: Vec::new(),
        source: None,
        bounced: None,
        prankster_boosted: None,
        boosts: Vec::new(),
        tracks_target: data.tracks_target == Some(true),
        bypasses_sub: data.flags.contains(&ps_data::MoveFlag::Bypasssub),
        landing: true,
    }
}
