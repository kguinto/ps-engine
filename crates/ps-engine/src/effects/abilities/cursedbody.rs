//! Cursed Body: three times in ten, disables the move that hurt its holder.
//!
//! Its Disable isn't ported yet (`moves/disable.rs` has the move's), so a battle stops if
//! it happens. The roll is made, as Showdown makes it, so the battle carries on when it
//! doesn't.

use std::borrow::Cow;

use crate::effects::{DamagingHit, Hooks};
use crate::{EffectMoment, EffectName, Moment, Question, RollId, RollTarget, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let attacker = battle.state.pokemon(hit.user);
            // Struggle, Max Moves and moves that hit later can't be disabled, and an
            // attacker that has Disable already isn't rolled for. Of those moves, only
            // Struggle is ported.
            if attacker.volatiles().contains("disable") || crate::moves::struggle::is(hit.usable.id)
            {
                return Ok(());
            }
            let (Some(position), Some(target)) = (
                battle.state.position(holder),
                battle.state.position(hit.user),
            ) else {
                return Ok(());
            };
            let name = EffectName::new("cursedbody").expect("an effect");
            let occurrence = battle.count_use(position, name);
            let id = RollId {
                turn: battle.state.turn(),
                moment: Moment::Effect(EffectMoment {
                    user: position,
                    effect: name,
                    target: Some(RollTarget::Position(target)),
                    hit: None,
                    stage: None,
                }),
                occurrence,
                question: Question::Activates,
            };
            if battle.dice.chance(id, 3, 10)? {
                return Err(StepError::Unported(Cow::Borrowed(
                    "Cursed Body disabling a move",
                )));
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
