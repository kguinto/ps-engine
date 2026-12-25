//! Thermal Exchange: raises its holder's Attack by one stage whenever a Fire attack
//! hurts it, and keeps it from being burned.
//!
//! The attacker causes the raise, as Showdown's `boost` takes it from the event. It
//! refuses a burn (Showdown's `onSetStatus`, through the event runner in
//! `status_guards.rs`), saying `-immune|p2a: Baxcalibur|[from] ability: Thermal Exchange`
//! only when a status move such as Will-O-Wisp tried, and refusing loudly. A holder
//! that's burned anyway, as one hit while a move with Mold Breaker ignored the ability
//! would be, is cured at the next check for waiting effects (`onUpdate`):
//! `-activate|p2a: Baxcalibur|ability: Thermal Exchange`, then its cure. It's breakable,
//! so a move whose user has Mold Breaker ignores it (`broken_abilities.rs`).

use crate::effects::{DamagingHit, Hook, Hooks};
use crate::set_status::move_status;
use crate::status_guards::{Refusal, Starting};
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, StatusId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let kinds = [TypeName::Fire];
            let changes = [(BoostStat::Atk, 1)];
            super::raise_when_hit(
                battle,
                holder,
                hit,
                Some(&kinds),
                &changes,
                "thermalexchange",
            )
        },
    }),
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).status() == Some(StatusId::Brn) {
                battle.add_activate(holder, Arg::Effect(thermal_exchange()));
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    set_status: Some(|battle, _, attempt| {
        if attempt.what != Starting::Status(StatusId::Brn) {
            return Ok(None);
        }
        if move_status(battle, attempt.effect).is_some() {
            let from = Arg::from_effect(thermal_exchange());
            let args = vec![battle.pokemon_arg(attempt.target), from];
            battle.add(LineKind::Immune, args);
        }
        Ok(Some(Refusal::Loud))
    }),
    ..Hooks::NONE
};

fn thermal_exchange() -> Effect {
    Effect::Ability(AbilityId::new("thermalexchange").expect("an ability"))
}
