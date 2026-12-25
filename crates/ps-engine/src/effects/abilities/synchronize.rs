//! Synchronize: when someone else gives its holder a burn, paralysis or poison, it tries
//! to give them the same.
//!
//! Once the status has started (Showdown's `onAfterSetStatus`, `after_set_status.rs`),
//! it says `-activate|p2a: Alakazam|ability: Synchronize` and tries to give the status
//! to whoever gave it, as Showdown's `trySetStatus`. It passes on neither sleep nor
//! freezing, nothing its holder gave itself, and not Toxic Spikes' poison.
//!
//! Showdown passes the status on with a stand-in for a move that gives it, not as the
//! ability ([`Battle::try_set_status_naming`](crate::battle::Battle::try_set_status_naming)):
//! so the abilities that keep a status off say so as they would for a status move, the
//! `-status` line names no cause, and Safeguard and Misty Terrain say they stopped it,
//! but Flower Veil and Electric Terrain don't.

use crate::after_set_status::AfterSetStatus;
use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    after_set_status: Some(AfterSetStatus {
        priority: 0,
        run: |battle, holder, set| {
            let toxic_spikes =
                matches!(set.effect, Effect::Move(id) if id.as_str() == "toxicspikes");
            if set.source == holder
                || toxic_spikes
                || matches!(set.status, StatusId::Slp | StatusId::Frz)
            {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("synchronize").expect("an ability"));
            battle.add_activate(holder, Arg::Effect(ability));
            battle.try_set_status_naming(set.source, set.status, holder, ability)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
