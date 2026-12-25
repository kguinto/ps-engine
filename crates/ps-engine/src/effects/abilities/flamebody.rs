//! Flame Body: three times in ten, burns an attacker that makes contact with its holder.
//!
//! It rolls whenever a contact move hurts its holder, even if the attacker can't be
//! burned, then tries to burn the attacker, as Showdown's `trySetStatus`. The burn names
//! the ability and its holder: `-status|p1a: Garchomp|brn|[from] ability: Flame
//! Body|[of] p2a: Talonflame`. The roll is named like Cursed Body's:
//! `t3:p2a:flamebody:p1a:activates`.

use ps_data::MoveFlag;

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, EffectMoment, Moment, Question, RollId, RollTarget, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            // Protective Pads would stop it, but no item that does is ported.
            if !hit.usable.data.flags.contains(&MoveFlag::Contact) {
                return Ok(());
            }
            let Some(position) = battle.state.position(holder) else {
                return Ok(());
            };
            let ability = Effect::Ability(AbilityId::new("flamebody").expect("an ability"));
            let name = ability.name();
            let occurrence = battle.count_use(position, name);
            let id = RollId {
                turn: battle.state.turn(),
                moment: Moment::Effect(EffectMoment {
                    user: position,
                    effect: name,
                    target: battle.state.position(hit.user).map(RollTarget::Position),
                    hit: None,
                    stage: None,
                }),
                occurrence,
                question: Question::Activates,
            };
            if battle.dice.chance(id, 3, 10)? {
                battle.try_set_status(hit.user, StatusId::Brn, holder, ability)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
