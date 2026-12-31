//! The `AfterMoveSecondary` event: what acts on the targets once an attack's hits are
//! done, as Showdown's `hitStepMoveHitLoop` asks after its last check for effects waiting
//! to act (`attack.rs`). Champions' own `hitStepMoveHitLoop` asks it even when Sheer
//! Force took the move's side effects away, unlike the main games', but only from
//! 2026.9.9: the Showdown each patch before then is checked against skips it then, and
//! the `EmergencyExit` event after it too ([`suppressed`]). Freeze thaws there
//! when the attack thaws its target, as Scald does (`conditions/freeze.rs`), Berserk
//! raises Special Attack, and an Eject Button or a Red Card is used up.
//!
//! Showdown asks the move's own `onAfterMoveSecondary` first, alone, but no move in
//! Champions has one. Then, with `runEvent`, the effects of every target the last hit
//! reached, all in one list, through the event runner (`event_runner.rs`), but only
//! of each target that is still on the field or whose attacker is (`event_holders.rs`),
//! as faints are told before this: Misty Explosion that knocks out its user and a
//! target leaves that target's Color Change out, so it can't tie. Each answers
//! [`Hooks::after_move_secondary`] from its own file, with Showdown's priority. No effect
//! in Champions has an `onSourceAfterMoveSecondary`, `onAllyAfterMoveSecondary`,
//! `onFoeAfterMoveSecondary` or `onAnyAfterMoveSecondary`, so only the targets' own are
//! collected.
//!
//! Handlers of two targets with the same Speed tie, as two frozen foes hit by Matcha
//! Gotcha do. Showdown shuffles them, and the tie is rolled, named after the use of the
//! move: `t3:p1a:matchagotcha:after-move-secondary:effect-order`. The harness gives
//! Showdown's shuffle the same name (`names.ts`).

use std::ops::ControlFlow;

use crate::attack::Attack;
use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::event_runner;
use crate::moves::Usable;
use crate::{
    Effect, EffectMoment, Handler, Moment, PatchId, PokemonId, Question, RollId, Stage, StepError,
};

/// The first patch whose Showdown asks the event, and `EmergencyExit` after it, even when
/// Sheer Force took the attack's side effects away.
const ASKED_UNDER_SHEER_FORCE_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Whether Sheer Force stops the event and the `EmergencyExit` event after it for
/// `attack`, as the Showdown each patch before [`ASKED_UNDER_SHEER_FORCE_FROM`] is
/// checked against does when the move `hasSheerForce` and its user has the ability.
pub(crate) fn suppressed(battle: &Battle<'_>, attack: &Attack<'_>) -> bool {
    battle.state.patch() < ASKED_UNDER_SHEER_FORCE_FROM
        && effects::drops_side_effects(battle, attack.user, attack.usable.data)
}

/// What an effect does once an attack that reached its holder is done, and its
/// priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct AfterMoveSecondary {
    /// Showdown's `onAfterMoveSecondaryPriority`.
    pub priority: i8,
    /// Called with the holder, the attack's user, the attack and the HP its hits took
    /// from all its targets: Showdown's `totalDamage`.
    pub run: fn(&mut Battle<'_>, PokemonId, PokemonId, &Usable, u32) -> Result<(), StepError>,
}

/// Runs the `AfterMoveSecondary` event once `attack` is done with `targets`, the
/// Pokémon its last hit reached, its hits having taken `total_damage` HP.
///
/// # Errors
///
/// If a handler returns one, or a roll can't be made.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    targets: &[PokemonId],
    total_damage: u32,
) -> Result<(), StepError> {
    let hook = |hooks: &Hooks| {
        hooks
            .after_move_secondary
            .map(|hook| (hook.priority, hook.run))
    };
    let mut found = Vec::new();
    for &target in targets {
        // Once both the target and the user have fainted, as after Misty Explosion, the
        // target's effects aren't asked.
        if battle.event_holders(target, Some(attack.user)).own {
            found.extend(event_runner::on_pokemon(
                battle,
                target,
                Handler::AfterMoveSecondary,
                hook,
            ));
        }
    }
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: attack.position,
            effect: Effect::Move(attack.usable.id).name(),
            target: None,
            hit: None,
            stage: Some(Stage::AfterMoveSecondary),
        }),
        occurrence: attack.occurrence,
        question: Question::EffectOrder,
    };
    battle.run_event(name, found, |battle, handler| {
        let holder = handler
            .pokemon()
            .expect("only a Pokémon's effects are collected");
        (handler.hook)(battle, holder, attack.user, attack.usable, total_damage)?;
        Ok(ControlFlow::Continue(()))
    })
}
