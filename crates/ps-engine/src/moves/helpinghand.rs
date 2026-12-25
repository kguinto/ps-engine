//! Helping Hand: makes an ally's move this turn stronger.
//!
//! It fails unless the ally has yet to move this turn, or came in this turn. It starts a
//! condition on the ally that lasts until the end of the turn, which says so each time
//! it's started, and again if it's used on the same ally twice. The condition makes
//! the ally's attack half as strong again, at priority 10 in the `BasePower` event
//! (`damage/base_power.rs`). Showdown multiplies by 1.5 again if it's used on the same
//! Pokémon twice in a turn, which takes Instruct or Dancer; neither is ported.
//!
//! It also holds the state struct [`HelpingHand`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::{BasePower, Hooks};
use crate::{Arg, LineKind};
use serde::{Deserialize, Serialize};

/// What the condition does beyond strengthening a move: it lasts until the end of the
/// turn, and ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does to its holder's attack.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 10,
        run: |_, _, _, _| Ok(Some(Modifier::ONE_AND_A_HALF)),
    }),
    ..Hooks::NONE
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    // Showdown's `newlySwitched` holds from coming in to the start of the next turn,
    // where `activeTurns` is counted, so a Pokémon on the field with no turns counted
    // came in this turn.
    try_hit: Some(|battle, _, target| {
        battle.state.pokemon(target).active_turns() == 0 || battle.will_move(target)
    }),
    hit: |battle, user, target| {
        // The condition lasts for this turn, and ends at its end.
        let helped = battle.state.pokemon(target).volatiles();
        if helped.get::<HelpingHand>().is_none() {
            battle.start_volatile(target, Volatile::HelpingHand(HelpingHand {}), Some(1));
        }
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(crate::Effect::Move(
                crate::MoveId::new("helpinghand").expect("Helping Hand is a move"),
            )),
            Arg::of(battle.pokemon_arg(user)),
        ];
        battle.add(LineKind::SingleTurn, args);
        Ok(true)
    },
};

/// Helping Hand's state: none of its own yet. Showdown keeps a multiplier, which grows
/// when it's used on the same Pokémon twice in a turn; that takes Instruct or Dancer,
/// which aren't ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpingHand {}
