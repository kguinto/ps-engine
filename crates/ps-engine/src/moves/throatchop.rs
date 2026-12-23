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
//! - as each turn starts, its holder's sound moves are disabled, in sight
//!   (`next_turn.rs`), as Showdown's `onDisableMove`;
//! - a sound move its holder chose before it started is stopped as it's about to be
//!   used: `cant|p2a: Noivern|move: Throat Chop`. No PP is taken. Showdown's
//!   `onBeforeMove`, at priority 6, after flinching (8) and before a foe's Imprison (4)
//!   (`move_checks.rs`).
//!
//! Its `onModifyMove` stops a sound move another move calls, such as Sleep Talk's; no
//! move that calls another is ported, so it isn't either. Baton Pass passes the
//! condition on, as Showdown has no `noCopy` for it.

use super::AttackHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, ThroatChop, Volatile};
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag};
use ps_data::MoveFlag;

fn effect() -> Effect {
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
            Arg::Pokemon(battle.pokemon_ref(hit.target)),
            Arg::Effect(effect()),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(())
    }),
    ..AttackHooks::NONE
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
    end: Some(|battle, holding, effect| {
        if let Holding::Pokemon(holder) = holding {
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(effect),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: false,
    drag_out: None,
};

/// Whether a Pokémon's Throat Chop condition stops it using a move: it's there, and the
/// move is a sound move.
pub(crate) fn blocks(battle: &Battle<'_>, pokemon: PokemonId, id: MoveId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<ThroatChop>()
        .is_some()
        && battle.patch.moves[id.as_str()]
            .flags
            .contains(&MoveFlag::Sound)
}

/// Stops a sound move as its user, under Throat Chop, is about to use it, and says so.
pub(crate) fn stops_move(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if !blocks(battle, user, id) {
        return false;
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(effect()),
    ];
    battle.add(LineKind::Cant, args);
    true
}
