//! Counter and Mirror Coat: they hit back at the last foe whose physical attack (Counter)
//! or special attack (Mirror Coat) hurt their user this turn, for twice the HP it took.
//!
//! Chosen, each starts a condition of its own on its user before anything else in the
//! turn, even switches, as Showdown's `beforeTurnCallback` and its `beforeTurnMove`
//! action (`before_turn.rs`), from the move's hook table. The condition lasts until the
//! end of the turn and says nothing. Each hit of a foe's attack of the right kind that
//! does damage to its holder, even 0, notes where the foe was and twice the HP that hit
//! took, replacing what it noted before (its `onDamagingHit`, from the condition's hook
//! table, which the `DamagingHit` event runs with the other effects that react to being
//! hurt, `one_hit.rs`). A hit of another kind changes nothing.
//!
//! The move is chosen with no target. In doubles, Showdown aims it at a foe picked at
//! random (`targets.rs`), then, as its condition's `onRedirectTarget` (from the
//! condition's hook table, `scripted_target.rs`), at whoever is now in the position it
//! noted. It fails (`-fail`) if its user has no condition, as when
//! another move called it, or the condition noted nothing (its `onTry`). Its damage is
//! what was noted, or 1 if that was 0, which nothing changes (`damage.rs`); type
//! immunity and accuracy still apply.
//!
//! It also holds the state struct [`Counter`], which serves both Counter and Mirror
//! Coat: the matching variants of [`Volatile`](crate::conditions::Volatile) wrap it.

use super::AttackHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::damage::Hit;
use crate::effects::{DamagingHit, Hooks};
use crate::scripted_target::RedirectTarget;
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{MoveId, PokemonId, Position};
use ps_data::MoveCategory;
use serde::{Deserialize, Serialize};

pub(super) const COUNTER: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| try_use(battle, user, "counter")),
    damage: Some(|battle, user, _| damage(battle, user, "counter")),
    ..AttackHooks::NONE
};

pub(super) const MIRROR_COAT: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| try_use(battle, user, "mirrorcoat")),
    damage: Some(|battle, user, _| damage(battle, user, "mirrorcoat")),
    ..AttackHooks::NONE
};

/// The move's `onTry`: it fails if its user has no condition from it, or the condition
/// noted nothing.
fn try_use(battle: &Battle<'_>, user: PokemonId, id: &str) -> Option<Refusal> {
    let id = MoveId::new(id).expect("a move");
    noted(battle, user, id)
        .is_none_or(|counter| counter.slot.is_none())
        .then_some(Refusal::Loud)
}

/// The move's `damageCallback`: what its condition noted, or 1 if that was 0.
fn damage(battle: &Battle<'_>, user: PokemonId, id: &str) -> u32 {
    let id = MoveId::new(id).expect("a move");
    noted(battle, user, id).map_or(0, |counter| counter.damage.max(1))
}

/// What the condition does beyond noting hits: it lasts until the end of the turn, ends
/// saying nothing, and Baton Pass doesn't pass it on.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: true,
    // It has no line of its own.
    visibility: Visibility::Internal,
    drag_out: None,
};

/// The kind of attack each move hits back at, by its id.
fn kind(id: MoveId) -> Option<MoveCategory> {
    match id.as_str() {
        "counter" => Some(MoveCategory::Physical),
        "mirrorcoat" => Some(MoveCategory::Special),
        _ => None,
    }
}

/// The condition each move starts, with nothing noted yet.
fn fresh(id: MoveId) -> Option<Volatile> {
    let nothing = Counter {
        slot: None,
        damage: 0,
    };
    match kind(id)? {
        MoveCategory::Physical => Some(Volatile::Counter(nothing)),
        _ => Some(Volatile::MirrorCoat(nothing)),
    }
}

/// What a Pokémon's condition from one of the moves has noted, if it has the condition.
fn noted(battle: &Battle<'_>, pokemon: PokemonId, id: MoveId) -> Option<Counter> {
    let state = battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .find(id.as_str())?;
    match *state.condition() {
        Volatile::Counter(counter) | Volatile::MirrorCoat(counter) => Some(counter),
        _ => None,
    }
}

/// What either move does at the moments the event runner runs: before anything else in
/// the turn, it starts its condition on its user (`beforeTurnCallback`).
pub(crate) const EVENTS: Hooks = Hooks {
    before_turn: Some(before_turn),
    ..Hooks::NONE
};

/// What Counter's condition does at the moments the event runner runs: it aims its
/// holder's move where it noted (`onRedirectTarget`, priority -1), and notes each hit
/// of a physical attack by a foe that hurts its holder (`onDamagingHit`).
pub(crate) const COUNTER_EVENTS: Hooks = Hooks {
    redirect_target: Some(REDIRECT),
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, damage| {
            note(battle, holder, hit, damage, MoveCategory::Physical);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// What Mirror Coat's condition does at the moments the event runner runs: as Counter's,
/// but noting special attacks.
pub(crate) const MIRROR_COAT_EVENTS: Hooks = Hooks {
    redirect_target: Some(REDIRECT),
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, damage| {
            note(battle, holder, hit, damage, MoveCategory::Special);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

const REDIRECT: RedirectTarget = RedirectTarget {
    priority: -1,
    run: redirect,
};

/// Starts the move's condition on its user, before anything else in the turn, unless
/// it's there already, as Showdown's `addVolatile`.
fn before_turn(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) {
    let Some(condition) = fresh(id) else {
        return;
    };
    if !battle.state.pokemon(user).volatiles().contains(id.as_str()) {
        battle.start_volatile(user, condition, Some(1));
    }
}

/// Notes a hit that did `damage` HP to the condition's holder, if it's of the kind the
/// condition hits back at, from a foe: the condition's `onDamagingHit`. It replaces what
/// was noted before.
fn note(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    damage: u32,
    kind: MoveCategory,
) {
    if hit.user.side == holder.side || hit.usable.data.category != kind {
        return;
    }
    let Some(slot) = battle.state.position(hit.user) else {
        return;
    };
    let noted = Counter {
        slot: Some(slot),
        damage: 2 * damage,
    };
    let condition = match kind {
        MoveCategory::Physical => Volatile::Counter(noted),
        _ => Volatile::MirrorCoat(noted),
    };
    battle.change_volatile(holder, condition);
}

/// Where the move is aimed in doubles, if it's the move whose condition its user has and
/// the condition noted somewhere: the condition's `onRedirectTarget`. Each condition
/// answers only for its own move, so the one named after the move is read.
fn redirect(battle: &Battle<'_>, holder: Bearer, user: PokemonId, id: MoveId) -> Option<Position> {
    if holder != Bearer::Pokemon(user) {
        return None;
    }
    kind(id)?;
    noted(battle, user, id)?.slot
}

/// Counter's or Mirror Coat's state: what it noted of the last attack of its kind by a
/// foe that hurt its holder this turn, as Showdown's `effectState.slot` and `damage`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counter {
    /// Where the foe was, or `None` if nothing was noted yet.
    pub slot: Option<Position>,
    /// Twice the HP the attack's hit took.
    pub damage: u32,
}
