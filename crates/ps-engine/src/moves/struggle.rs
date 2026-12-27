//! Struggle: what a Pokémon uses when it has no move it can use, as when Taunt, Disable,
//! a foe's Imprison, a Choice lock or Assault Vest have disabled them all, or they're out
//! of PP.
//!
//! It isn't one of its user's moves: the request offers it alone (`options.rs`), and any
//! move chosen then is Struggle (`turn_choice.rs`). It takes no PP. Showdown's
//! `onModifyMove` makes it typeless (`???`), so it gets no same-type bonus, every type
//! takes it normally and nothing that acts on a type acts on it (`moves::Usable::kind`),
//! and writes `-activate|p1a: Snorlax|move: Struggle` before the `move` line, which the
//! event runner runs from its hook table as the move's own handler (`modify_move.rs`).
//! It's aimed at a foe at random, even when it's chosen with no target in doubles, as
//! Showdown's `getTarget` ignores the target of a move aimed at random (`targets.rs`).
//!
//! Once it has done damage, its user loses a quarter of its maximum HP, rounded, and at
//! least 1, as Showdown's `applyRecoilDamage` for `struggleRecoil`. From 2026.9.9, its
//! last hit doing none to a target it reached costs the same, as when Disguise takes the
//! hit. That goes through Showdown's `directDamage`, not `damage`, so nothing that stops
//! damage, such as Rock Head, stops it, and the log says `[from] recoil`. From 2026.6.17,
//! a hit on a substitute takes it at once, as other recoil (`moves/substitute.rs`).
//!
//! In the Showdown 2026.6.17 is checked against, only damage costs it: a hit that did no
//! damage costs nothing. In the one each patch before it is checked against, the recoil
//! comes after the hits once any of them didn't fail, whatever damage they did, and a hit
//! on a substitute doesn't take it at once (`drain_and_recoil.rs`).

use super::AttackHooks;
use crate::arithmetic::hp_share_rounded;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PatchId, PokemonId, StepError};

/// The first patch whose Showdown takes the recoil only for damage, rather than for any
/// hit that didn't fail.
const ONLY_FOR_DAMAGE_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

/// The first patch whose Showdown takes the recoil again after a last hit that did no
/// damage to a target it reached.
const FOR_NO_DAMAGE_AGAIN_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Its id.
pub(crate) fn id() -> MoveId {
    MoveId::new("struggle").expect("Struggle is a move")
}

/// Whether a move is Struggle.
pub(crate) fn is(id: MoveId) -> bool {
    id.as_str() == "struggle"
}

/// What it does beyond its data: nothing at the points `AttackHooks` has. Its type, its
/// line and its recoil are done where they happen.
pub(super) const HOOKS: AttackHooks = AttackHooks::NONE;

/// What it does at the moments the event runner runs: its `onModifyMove` line.
pub(super) const EVENTS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: announce,
    }),
    ..Hooks::NONE
};

/// Writes Showdown's `onModifyMove` line for Struggle, before the `move` line. Its type
/// is worked out where it's used (`moves::Usable::kind`).
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn announce(
    battle: &mut Battle<'_>,
    _: Bearer,
    user: PokemonId,
    _: Option<PokemonId>,
    usable: &mut Usable,
) -> Result<bool, StepError> {
    battle.add_activate(user, Arg::Effect(Effect::Move(usable.id)));
    Ok(true)
}

/// Whether Struggle costs its recoil after hits that did no damage: when its last hit
/// reached a target and did it none, `last` holding whom it did damage to and how
/// much; in 2026.6.17, never; and before, once any hit didn't fail (`hit_any`).
pub(crate) fn costs_without_damage(
    battle: &Battle<'_>,
    hit_any: bool,
    last: &[(PokemonId, u32)],
) -> bool {
    let patch = battle.state.patch();
    if patch < ONLY_FOR_DAMAGE_FROM {
        hit_any
    } else if patch < FOR_NO_DAMAGE_AGAIN_FROM {
        false
    } else {
        last.iter().any(|&(_, damage)| damage == 0)
    }
}

/// Takes Struggle's recoil from its user: a quarter of its maximum HP, rounded, at least
/// 1, as Showdown's `directDamage`, which nothing stops.
pub(crate) fn recoil(battle: &mut Battle<'_>, user: PokemonId) {
    let pokemon = battle.state.pokemon(user);
    if pokemon.hp() == 0 {
        return;
    }
    let max = u32::from(pokemon.stats().hp);
    let amount = hp_share_rounded(max, 1, 4);
    let hp = u32::from(pokemon.hp()).saturating_sub(amount);
    let hp = u16::try_from(hp).expect("it's less than it had");
    battle.set_hp(user, hp);
    if hp == 0 {
        battle.queue_faint(user, Some(user), false);
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Hp(battle.hp_info(user)),
        Arg::from_arg(Arg::Text("recoil".into())),
    ];
    battle.add_with_hp(user, LineKind::Damage, args);
}
