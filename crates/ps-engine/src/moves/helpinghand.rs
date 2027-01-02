//! Helping Hand: makes an ally's move this turn stronger.
//!
//! It fails unless the ally has yet to move this turn, or came in this turn. It starts a
//! condition on the ally that lasts until the end of the turn, which says so each time
//! it's started, and again if it's used on the same ally twice, as Instruct can make it.
//! The condition makes the ally's attack half as strong again, at priority 10 in the
//! `BasePower` event (`damage/base_power.rs`), and half as strong again as that for each
//! time it was started again, as Showdown's `onRestart` multiplies its `multiplier` by
//! 1.5.
//!
//! It also holds the state struct [`HelpingHand`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{MoveHooks, OwnTryHit};
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::{BasePower, Hooks};
use crate::moves::HitOutcome;
use crate::trace::Bearer;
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
        run: |battle, holder, _, _| {
            let Bearer::Pokemon(holder) = holder else {
                unreachable!("Helping Hand is a Pokémon's condition")
            };
            let restarts = battle
                .state
                .pokemon(holder)
                .volatiles()
                .get::<HelpingHand>()
                .map_or(0, |helping| helping.restarts);
            // 1.5 for each time it was started, which stays a whole number of 4096ths.
            let modifier = (0..=restarts).fold(4096, |modifier, _| modifier * 3 / 2);
            Ok(Some(Modifier::of(modifier)))
        },
    }),
    ..Hooks::NONE
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    // Showdown's `newlySwitched` holds from coming in to the start of the next turn,
    // where `activeTurns` is counted, so a Pokémon on the field with no turns counted
    // came in this turn.
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        battle.state.pokemon(target).active_turns() == 0 || battle.will_move(target)
    })),
    hit: |battle, user, target| {
        // The condition lasts for this turn, and ends at its end.
        let helped = battle.state.pokemon(target).volatiles();
        if let Some(&HelpingHand { restarts }) = helped.get::<HelpingHand>() {
            let again = HelpingHand {
                restarts: restarts.saturating_add(1),
            };
            battle.change_volatile(target, Volatile::HelpingHand(again));
        } else {
            battle.start_volatile(
                target,
                Volatile::HelpingHand(HelpingHand::default()),
                Some(1),
            );
        }
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(crate::Effect::Move(
                crate::MoveId::new("helpinghand").expect("Helping Hand is a move"),
            )),
            Arg::of(battle.pokemon_arg(user)),
        ];
        battle.add(LineKind::SingleTurn, args);
        Ok(HitOutcome::Did)
    },
};

/// Helping Hand's state: how many times it was started again this turn, from which
/// Showdown's `multiplier` follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HelpingHand {
    /// How many times it was used on its holder again after the first.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub restarts: u8,
}

/// Whether a count is 0, which isn't saved.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
const fn is_zero(count: &u8) -> bool {
    *count == 0
}
