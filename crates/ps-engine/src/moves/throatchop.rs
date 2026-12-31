//! Throat Chop: an attack that stops its target using sound moves until the end of the
//! next turn.
//!
//! Its side effect, certain to come up but still rolled (`t1:p1a:throatchop:p2a:effect`),
//! starts a condition on the target, saying `-start|p2a: Noivern|Throat Chop|[silent]`,
//! unless it's already there or the target has fainted. The condition lasts 2 turns,
//! counted down at the end of each turn in step 22, by its holder's recorded speed
//! (`end_of_turn.rs`), and ends saying `-end|p2a: Noivern|Throat Chop|[silent]`. While
//! it's there:
//!
//! - as each turn starts, its holder's sound moves are disabled, in sight: Showdown's
//!   `onDisableMove`, in the `DisableMove` event (`disable_move.rs`);
//! - a sound move its holder chose before it started is stopped as it's about to be
//!   used: `cant|p2a: Noivern|move: Throat Chop`. No PP is taken. Showdown's
//!   `onBeforeMove`, at priority 6, after flinching (8) and before a foe's Imprison (4)
//!   (`move_checks.rs`).
//!
//! - a sound move another move calls, such as Sleep Talk, is stopped the same way as
//!   it's used, with no `move` line: Showdown's `onModifyMove` (`modify_move.rs`).
//!
//! Baton Pass passes the condition on, as Showdown has no `noCopy` for it.
//!
//! It also holds the state struct [`ThroatChop`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::AttackHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::disable_move::disable_each;
use crate::effects::Hooks;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag};
use ps_data::MoveFlag;
use serde::{Deserialize, Serialize};

pub(crate) fn effect() -> Effect {
    Effect::Move(MoveId::new("throatchop").expect("Throat Chop is a move"))
}

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        let target = battle.state.pokemon(hit.target);
        if target.hp() == 0 || target.volatiles().get::<ThroatChop>().is_some() {
            return Ok(());
        }
        battle.start_volatile(hit.target, Volatile::ThroatChop(ThroatChop {}), Some(2));
        let args = vec![
            battle.pokemon_arg(hit.target),
            Arg::BareEffect(effect()),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// What the condition does at the moments the event runner runs: it disables its
/// holder's sound moves as the turn starts, and stops one as its holder goes to use it
/// anyway (`onBeforeMove`, priority 6), or as another move calls it (`onModifyMove`).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(crate::move_checks::BeforeMove {
        priority: 6,
        run: |battle, _, user, id| Ok(!stops_move(battle, user, id)),
    }),
    modify_move: Some(crate::modify_move::ModifyMove {
        priority: 0,
        run: |battle, _, user, _, usable| Ok(!stops_move(battle, user, usable.id)),
    }),
    disable_move: Some(|battle, _, pokemon, disabled| {
        let battle = &*battle;
        disable_each(battle, pokemon, disabled, |id| sound(battle, id));
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond stopping sound moves: it lasts 2 turns, counted down
/// in step 22 of the end of the turn, and says so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(22),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: Some(|battle, bearer, effect| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::BareEffect(effect),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: false,
    visibility: Visibility::Log,
};

fn sound(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Sound)
}

/// Whether a Pokémon's Throat Chop condition stops it using a move: it's there, and the
/// move is a sound move.
fn blocks(battle: &Battle<'_>, pokemon: PokemonId, id: MoveId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<ThroatChop>()
        .is_some()
        && sound(battle, id)
}

/// Stops a sound move as its user, under Throat Chop, is about to use it, and says so.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !blocks(battle, user, id) {
        return false;
    }
    battle.add_cant(user, Arg::Effect(effect()));
    true
}

/// Throat Chop's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ThroatChop {}
