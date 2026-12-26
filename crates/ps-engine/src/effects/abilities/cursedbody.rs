//! Cursed Body: three times in ten, disables the move that hurt its holder, as the move
//! Disable does (`moves/disable.rs`), for 4 turns, naming the ability.
//!
//! It reacts as its holder is hurt (`DamagingHit`), so not when a substitute takes the
//! hit, and Sheer Force doesn't stop it. The roll is named after the holder and its
//! attacker: `t1:p2a:cursedbody:p1a:activates`. Struggle, and an attacker that has
//! Disable already, aren't rolled for. Showdown rolls before it checks anything else, so
//! the roll is made even when the Disable then fails, as when the attacker has used the
//! last PP of the move.

use ps_data::MoveFlag;

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, EffectMoment, EffectName, Moment, Question, RollId, RollTarget};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let attacker = battle.state.pokemon(hit.user);
            // Struggle and moves that hit later, as Future Sight does, can't be disabled,
            // and an attacker that has Disable already isn't rolled for.
            let later = hit.usable.data.flags.contains(&MoveFlag::Futuremove);
            if attacker.volatiles().contains("disable")
                || crate::moves::struggle::is(hit.usable.id)
                || later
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
                let ability = Effect::Ability(AbilityId::new("cursedbody").expect("an ability"));
                crate::moves::disable::start(battle, hit.user, holder, ability)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
